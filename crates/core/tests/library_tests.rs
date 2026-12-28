use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use latex_resume_core::library::{
    CreateResumeRequest, SaveResumeRequest, TailorResumeRequest, UpdateDocMetaRequest,
    UpdateResumeMetaRequest, check_library_health, create_resume, create_snapshot, delete_doc,
    delete_resume, diff_resume_versions, diff_two_resumes, duplicate_resume, ensure_library,
    export_resume_bundle, get_resume, import_doc_bytes, import_doc_file, list_docs, list_resumes,
    list_snapshots, read_doc_preview, restore_snapshot, save_resume_content, set_active_resume,
    tailor_resume_from_base, update_doc_meta, update_resume_meta, validate_slug,
};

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
        "latex-resume-lib-{prefix}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

struct TempGuard(PathBuf);
impl Drop for TempGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn library_crud_snapshots_diff_restore_and_export() {
    let tmp = TempGuard(temp_dir("crud"));
    let root = tmp.0.join("library");

    // 1. ensure_library bootstraps default fictional starter resume
    let cfg = ensure_library(&root, &skill_dir()).unwrap();
    assert_eq!(cfg.active_resume_id.as_deref(), Some("starter-zh"));
    assert_eq!(list_resumes(&root).unwrap().len(), 1);

    // 2. Create custom role resume
    let created = create_resume(
        &root,
        &skill_dir(),
        CreateResumeRequest {
            title: "Rust 后端架构".to_string(),
            id: Some("backend-rust".to_string()),
            target_role: "Senior Rust Engineer".to_string(),
            company: "Example Corp".to_string(),
            tags: vec!["Rust".to_string(), "Backend".to_string(), "rust".to_string()],
            lang: "zh".to_string(),
            template_id: "engineering".to_string(),
            paper: "letter".to_string(),
            font_size: 10.5,
            pages: 1,
            initial_source: Some("# 林知遥\n杭州 · example@example.com\n## 经历\n### 示例公司 | 工程师 | 2025–2026\n- 第一版要点。\n".to_string()),
            initial_jd: Some("Looking for Rust distributed systems engineer.".to_string()),
        },
    )
    .unwrap();
    assert_eq!(created.meta.id, "backend-rust");
    assert_eq!(created.meta.tags, vec!["Rust", "Backend"]);
    assert_eq!(created.meta.paper, "letter");
    assert_eq!(created.snapshots.len(), 1);
    let init_snap_id = created.snapshots[0].id.clone();

    // 3. Save with auto_snapshot deduplication
    let (_, auto1) = save_resume_content(
        &root,
        "backend-rust",
        SaveResumeRequest {
            source: created.source.clone(),
            evidence: None,
            jd: None,
            auto_snapshot: true,
            snapshot_label: None,
        },
    )
    .unwrap();
    assert!(auto1.is_none(), "identical content should dedup auto snapshot");

    let v2_source = "# 林知遥\n杭州 · example@example.com\n## 经历\n### 示例公司 | 高级工程师 | 2025–2026\n- 第一版要点。\n- 第二版新增性能优化成果。\n";
    let (_, auto2) = save_resume_content(
        &root,
        "backend-rust",
        SaveResumeRequest {
            source: v2_source.to_string(),
            evidence: Some("# Updated Evidence\nBenchmark log attached.\n".to_string()),
            jd: None,
            auto_snapshot: true,
            snapshot_label: Some("投递前修改".to_string()),
        },
    )
    .unwrap();
    assert!(auto2.is_some());

    // 4. Manual snapshot + update meta
    let manual = create_snapshot(&root, "backend-rust", "终稿里程碑", "manual").unwrap();
    assert_eq!(manual.trigger, "manual");
    let updated_meta = update_resume_meta(
        &root,
        &skill_dir(),
        "backend-rust",
        UpdateResumeMetaRequest {
            template_id: Some("quant-developer".to_string()),
            font_size: Some(11.0),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(updated_meta.template_id, "quant-developer");
    assert_eq!(updated_meta.font_size, 11.0);

    // 5. Diff initial snapshot vs current
    let diff = diff_resume_versions(&root, "backend-rust", &init_snap_id, "current").unwrap();
    assert!(diff.insertions >= 2);
    assert!(diff.deletions >= 1);
    assert!(diff.lines.iter().any(|l| l.kind == "insert" && l.text.contains("第二版新增")));

    // 6. Restore initial snapshot -> creates pre_restore backup automatically
    let before_count = list_snapshots(&root, "backend-rust").unwrap().len();
    let restored = restore_snapshot(&root, "backend-rust", &init_snap_id).unwrap();
    assert!(restored.source.contains("### 示例公司 | 工程师 | 2025–2026"));
    assert!(!restored.source.contains("第二版新增"));
    assert_eq!(restored.meta.template_id, "engineering");
    assert_eq!(restored.snapshots.len(), before_count + 1);
    assert!(restored.snapshots.iter().any(|s| s.trigger == "pre_restore"));

    // 7. Duplicate & export ZIP bundle
    let dup = duplicate_resume(&root, "backend-rust", Some("英文变体")).unwrap();
    assert_eq!(dup.meta.title, "英文变体");
    assert_ne!(dup.meta.id, "backend-rust");
    let zip_path = tmp.0.join("bundle.zip");
    export_resume_bundle(&root, "backend-rust", &zip_path).unwrap();
    assert!(zip_path.is_file());
    let zfile = std::fs::File::open(&zip_path).unwrap();
    let mut archive = zip::ZipArchive::new(zfile).unwrap();
    assert!(archive.by_name("resume.md").is_ok());
    assert!(archive.by_name("evidence.md").is_ok());
    assert!(archive.by_name("jd.md").is_ok());
    drop(archive);

    // 8. Delete non-active resume preserves active_resume_id; deleting active falls back cleanly
    set_active_resume(&root, "backend-rust").unwrap();
    delete_resume(&root, &dup.meta.id).unwrap();
    assert!(get_resume(&root, &dup.meta.id).is_err());
    let cfg_after_non_active = ensure_library(&root, &skill_dir()).unwrap();
    assert_eq!(
        cfg_after_non_active.active_resume_id.as_deref(),
        Some("backend-rust"),
        "deleting a non-active resume must preserve active_resume_id"
    );

    delete_resume(&root, "backend-rust").unwrap();
    let cfg_after_active = ensure_library(&root, &skill_dir()).unwrap();
    assert_eq!(
        cfg_after_active.active_resume_id.as_deref(),
        Some("starter-zh"),
        "deleting the active resume must fall back to a remaining resume"
    );
}

#[test]
fn library_docs_hub_import_preview_and_security() {
    let tmp = TempGuard(temp_dir("docs"));
    let root = tmp.0.join("library");
    ensure_library(&root, &skill_dir()).unwrap();

    // Slug traversal rejected
    for bad in ["../escape", "a/b", "", ".hidden", "bad space"] {
        assert!(validate_slug(bad).is_err(), "should reject slug: {bad}");
    }

    // Import Markdown work doc
    let md_doc = import_doc_bytes(
        &root,
        "2025-perf-review.md",
        b"# 2025 Project Summary\nReduced tail latency by 35% under 10k QPS benchmark.\n",
        Some("2025 季度绩效与项目复盘"),
        "work-doc",
        "核心量化数据来源",
        &["perf".to_string(), "2025".to_string()],
    )
    .unwrap();
    assert_eq!(md_doc.kind, "markdown");
    let md_prev = read_doc_preview(&root, &md_doc.id).unwrap();
    assert!(md_prev.text_content.unwrap().contains("35%"));

    // Import real PDF original resume and render page 1 preview via hayro
    let sample_pdf = repo_root().join("examples/example-zh.pdf");
    let pdf_doc = import_doc_file(
        &root,
        &sample_pdf,
        Some("原始中文简历存档"),
        "original-resume",
        "虚构样例 PDF",
        &["original".to_string()],
    )
    .unwrap();
    assert_eq!(pdf_doc.kind, "pdf");
    let pdf_prev = read_doc_preview(&root, &pdf_doc.id).unwrap();
    assert_eq!(pdf_prev.page_count, Some(1));
    assert_eq!(pdf_prev.preview_images.len(), 1);
    assert!(PathBuf::from(&pdf_prev.preview_images[0]).is_file());

    // Update doc metadata & link to resume
    let updated = update_doc_meta(
        &root,
        &pdf_doc.id,
        UpdateDocMetaRequest {
            linked_resume_ids: Some(vec!["starter-zh".to_string()]),
            notes: Some("已核对正文".to_string()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(updated.linked_resume_ids, vec!["starter-zh"]);

    // Reject malicious SVG, invalid PDF, unsupported extensions
    assert!(
        import_doc_bytes(
            &root,
            "evil.svg",
            b"<svg><script>alert(1)</script></svg>",
            None,
            "asset",
            "",
            &[]
        )
        .is_err()
    );
    assert!(
        import_doc_bytes(&root, "fake.pdf", b"not a pdf", None, "original-resume", "", &[])
            .is_err()
    );
    assert!(
        import_doc_bytes(&root, "payload.exe", b"MZ...", None, "other", "", &[]).is_err()
    );

    // Delete doc cleans stored file and rendered preview
    let preview_file = PathBuf::from(&pdf_prev.preview_images[0]);
    delete_doc(&root, &pdf_doc.id).unwrap();
    assert!(!preview_file.exists());
    assert_eq!(list_docs(&root).unwrap().len(), 1);
}

#[test]
fn library_cross_resume_diff_and_tailor_workflow() {
    let tmp = TempGuard(temp_dir("tailor-diff"));
    let root = tmp.0.join("library");
    ensure_library(&root, &skill_dir()).unwrap();

    let tailored = tailor_resume_from_base(
        &root,
        &skill_dir(),
        TailorResumeRequest {
            source_id: "starter-zh".to_string(),
            title: "量化研发定制版".to_string(),
            target_role: "Quant Developer".to_string(),
            company: "Alpha Fund".to_string(),
            tags: vec!["quant".to_string(), "示例".to_string()],
            jd: "Rust C++ low-latency matching engine".to_string(),
        },
    )
    .unwrap();

    assert_eq!(tailored.meta.target_role, "Quant Developer");
    assert_eq!(tailored.meta.company, "Alpha Fund");
    assert!(tailored.jd.contains("low-latency"));
    assert!(tailored.meta.tags.contains(&"quant".to_string()));
    assert!(tailored.snapshots.iter().any(|s| s.label.contains("定制")));

    // Edit tailored copy and diff against starter-zh
    let updated_src = format!("{}\n- 新增低延迟撮合引擎优化成果。\n", tailored.source.trim_end());
    save_resume_content(
        &root,
        &tailored.meta.id,
        SaveResumeRequest {
            source: updated_src,
            evidence: None,
            jd: None,
            auto_snapshot: false,
            snapshot_label: None,
        },
    )
    .unwrap();

    let diff = diff_two_resumes(&root, "starter-zh", &tailored.meta.id).unwrap();
    assert_eq!(diff.from_ref, "starter-zh");
    assert_eq!(diff.to_ref, tailored.meta.id);
    assert!(diff.insertions >= 1);
    assert!(diff.lines.iter().any(|l| l.kind == "insert" && l.text.contains("低延迟撮合引擎")));

    // Self-diff should be rejected clearly
    let self_err = diff_two_resumes(&root, "starter-zh", "starter-zh").unwrap_err();
    assert!(self_err.contains("itself"), "unexpected error: {self_err}");
}

#[test]
fn library_health_check_detects_tampered_doc_dangling_link_and_placeholder() {
    let tmp = TempGuard(temp_dir("health-check"));
    let root = tmp.0.join("library");
    ensure_library(&root, &skill_dir()).unwrap();

    // Clean starter library should pass health check
    let initial = check_library_health(&root, &skill_dir()).unwrap();
    assert!(initial.healthy, "unexpected initial issues: {:?}", initial);
    assert_eq!(initial.total_resumes, 1);

    // Import a valid markdown doc and link it to a non-existent resume ID
    let doc = import_doc_bytes(
        &root,
        "notes.md",
        b"# Work Notes\n- Shipped v1\n",
        Some("Work Notes"),
        "work-doc",
        "",
        &[],
    )
    .unwrap();
    update_doc_meta(
        &root,
        &doc.id,
        UpdateDocMetaRequest {
            linked_resume_ids: Some(vec!["starter-zh".to_string(), "ghost-resume".to_string()]),
            ..Default::default()
        },
    )
    .unwrap();

    // Corrupt stored doc file on disk to trigger SHA-256 mismatch
    fs::write(root.join("docs/files").join(&doc.filename), b"tampered").unwrap();

    // Inject a leftover TODO placeholder and unbacked metric into starter-zh
    let starter = get_resume(&root, "starter-zh").unwrap();
    save_resume_content(
        &root,
        "starter-zh",
        SaveResumeRequest {
            source: format!("{}\n- TODO: 补充 97.5% 命中率数据。\n", starter.source.trim_end()),
            evidence: Some(String::new()),
            jd: None,
            auto_snapshot: false,
            snapshot_label: None,
        },
    )
    .unwrap();

    let after = check_library_health(&root, &skill_dir()).unwrap();
    assert!(!after.healthy);
    assert!(after.total_issues >= 3);
    assert_eq!(after.resumes[0].placeholder_count, 1);
    assert!(after.resumes[0].unbacked_claim_count >= 1);
    assert!(after.docs[0].file_exists);
    assert!(!after.docs[0].sha256_valid);
    assert_eq!(after.docs[0].dangling_resume_links, vec!["ghost-resume"]);

    // Verify delete_resume prunes linked_resume_ids from docs/index.json cleanly
    let dup = duplicate_resume(&root, "starter-zh", Some("Temp Resume")).unwrap();
    update_doc_meta(
        &root,
        &doc.id,
        UpdateDocMetaRequest {
            linked_resume_ids: Some(vec!["starter-zh".to_string(), dup.meta.id.clone()]),
            ..Default::default()
        },
    )
    .unwrap();
    delete_resume(&root, &dup.meta.id).unwrap();
    let refreshed_docs = list_docs(&root).unwrap();
    assert_eq!(refreshed_docs[0].linked_resume_ids, vec!["starter-zh"]);

    // Verify missing declared avatar & invalid paper are reported by check_library_health
    let meta_path = root.join("resumes/starter-zh/meta.json");
    let mut meta_val: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&meta_path).unwrap()).unwrap();
    meta_val["paper"] = serde_json::json!("tabloid");
    meta_val["avatar"] = serde_json::json!("missing-photo.png");
    fs::write(&meta_path, serde_json::to_string_pretty(&meta_val).unwrap()).unwrap();
    let meta_check = check_library_health(&root, &skill_dir()).unwrap();
    assert!(
        meta_check.resumes[0]
            .issues
            .iter()
            .any(|s| s.contains("Invalid paper"))
    );
    assert!(
        meta_check.resumes[0]
            .issues
            .iter()
            .any(|s| s.contains("missing-photo.png"))
    );
}
