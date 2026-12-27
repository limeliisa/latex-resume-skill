use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use latex_resume_core::backup::{
    ConflictStrategy, export_library_backup, restore_library_backup, verify_library_backup,
};
use latex_resume_core::library::{
    CreateResumeRequest, create_resume, create_snapshot, ensure_library, get_resume,
    import_doc_bytes, list_docs, list_resumes,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn skill_dir() -> PathBuf {
    repo_root().join("skills/latex-resume")
}

fn temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "latex-resume-backup-{prefix}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct TempGuard(PathBuf);
impl Drop for TempGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn backup_roundtrip_conflict_skip_and_rename_preserve_data() {
    let tmp = TempGuard(temp_dir("roundtrip"));
    let src_lib = tmp.0.join("src-lib");
    ensure_library(&src_lib, &skill_dir()).unwrap();

    create_resume(
        &src_lib,
        &skill_dir(),
        CreateResumeRequest {
            title: "后端主简历".to_string(),
            id: Some("backend-main".to_string()),
            target_role: "Rust Engineer".to_string(),
            company: "Example".to_string(),
            tags: vec!["rust".to_string()],
            lang: "zh".to_string(),
            template_id: "engineering".to_string(),
            paper: "a4".to_string(),
            font_size: 10.5,
            pages: 1,
            initial_source: Some("# 林知遥\n杭州\n## 工作经历\n- 优化吞吐 3 倍。\n".to_string()),
            initial_jd: None,
        },
    )
    .unwrap();
    create_snapshot(&src_lib, "backend-main", "发布前备份", "manual").unwrap();
    import_doc_bytes(
        &src_lib,
        "notes.md",
        b"# Work Notes\nThroughput +300%\n",
        Some("项目复盘"),
        "work-doc",
        "核心数据",
        &["perf".to_string()],
    )
    .unwrap();

    let zip_path = tmp.0.join("library-backup.zip");
    let exported = export_library_backup(&src_lib, &zip_path).unwrap();
    assert_eq!(exported.resume_count, 2);
    assert_eq!(exported.doc_count, 1);
    assert!(exported.total_files >= 6);

    // 1. Verify archive integrity independently
    let manifest = verify_library_backup(&zip_path).unwrap();
    assert_eq!(manifest.schema_version, 1);
    assert_eq!(manifest.resume_ids.len(), 2);

    // 2. Restore into a fresh library with Skip (starter-zh exists in fresh ensure_library, backend-main is new)
    let dst_lib = tmp.0.join("dst-lib");
    let r1 = restore_library_backup(&dst_lib, &skill_dir(), &zip_path, ConflictStrategy::Skip)
        .unwrap();
    assert_eq!(r1.restored_resumes, vec!["backend-main".to_string()]);
    assert_eq!(r1.skipped_resumes, vec!["starter-zh".to_string()]);
    assert_eq!(r1.restored_docs, 1);
    let restored_detail = get_resume(&dst_lib, "backend-main").unwrap();
    assert_eq!(restored_detail.snapshots.len(), 2);
    assert_eq!(list_docs(&dst_lib).unwrap().len(), 1);

    // 3. Restore again with Rename -> creates backend-main-restored-1 without overwriting existing
    let r2 = restore_library_backup(&dst_lib, &skill_dir(), &zip_path, ConflictStrategy::Rename)
        .unwrap();
    assert!(
        r2.renamed_resumes
            .iter()
            .any(|(old, new_id)| old == "backend-main" && new_id == "backend-main-restored-1")
    );
    assert_eq!(r2.restored_docs, 0);
    assert_eq!(r2.skipped_docs, 1);
    let renamed = get_resume(&dst_lib, "backend-main-restored-1").unwrap();
    assert_eq!(renamed.meta.id, "backend-main-restored-1");
    assert_eq!(list_resumes(&dst_lib).unwrap().len(), 4);
}

#[test]
fn backup_verify_rejects_zip_slip_and_sha256_tampering() {
    let tmp = TempGuard(temp_dir("security"));
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    // 1. Zip-Slip traversal entry
    let evil_zip = tmp.0.join("zip-slip.zip");
    {
        let mut zw = ZipWriter::new(File::create(&evil_zip).unwrap());
        zw.start_file("../escape.txt", opts).unwrap();
        zw.write_all(b"pwn").unwrap();
        zw.start_file("backup-manifest.json", opts).unwrap();
        zw.write_all(br#"{"schema_version":1,"created_at":"2026-01-01T00:00:00Z","app_version":"0.8.0","resume_ids":[],"doc_ids":[],"files":[]}"#).unwrap();
        zw.finish().unwrap();
    }
    assert!(verify_library_backup(&evil_zip).is_err());

    // 2. Tampered file hash
    let tampered_zip = tmp.0.join("tampered.zip");
    {
        let mut zw = ZipWriter::new(File::create(&tampered_zip).unwrap());
        zw.start_file("library.json", opts).unwrap();
        zw.write_all(b"{}").unwrap();
        zw.start_file("backup-manifest.json", opts).unwrap();
        zw.write_all(br#"{"schema_version":1,"created_at":"2026-01-01T00:00:00Z","app_version":"0.8.0","resume_ids":[],"doc_ids":[],"files":[{"path":"library.json","bytes":2,"sha256":"0000000000000000000000000000000000000000000000000000000000000000"}]}"#).unwrap();
        zw.finish().unwrap();
    }
    let err = verify_library_backup(&tampered_zip).unwrap_err();
    assert!(err.contains("SHA-256"), "expected SHA-256 mismatch error, got: {err}");

    // 3. Unmanifested extra file smuggled into archive
    let extra_zip = tmp.0.join("unmanifested.zip");
    {
        let mut zw = ZipWriter::new(File::create(&extra_zip).unwrap());
        zw.start_file("library.json", opts).unwrap();
        zw.write_all(b"{}").unwrap();
        zw.start_file("backup-manifest.json", opts).unwrap();
        zw.write_all(br#"{"schema_version":1,"created_at":"2026-01-01T00:00:00Z","app_version":"0.8.0","resume_ids":[],"doc_ids":[],"files":[]}"#).unwrap();
        zw.finish().unwrap();
    }
    let extra_err = verify_library_backup(&extra_zip).unwrap_err();
    assert!(
        extra_err.contains("Unmanifested"),
        "expected unmanifested file rejection, got: {extra_err}"
    );
}
