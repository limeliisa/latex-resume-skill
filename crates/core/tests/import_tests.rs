use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use latex_resume_core::import::{ImportResumeRequest, import_resume_into_library};
use latex_resume_core::library::list_docs;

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
        "latex-resume-import-{prefix}-{}-{nanos}",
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
fn import_legacy_workspace_migrates_source_evidence_settings_and_avatar() {
    let tmp = TempGuard(temp_dir("legacy"));
    let lib_root = tmp.0.join("library");
    let legacy = tmp.0.join("old-private-ws");
    fs::create_dir_all(&legacy).unwrap();

    // Minimal valid 1x1 PNG
    let tiny_png: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8,
        0xCF, 0xC0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    fs::write(legacy.join("me.png"), tiny_png).unwrap();
    fs::write(
        legacy.join("resume.md"),
        "# 顾星辰（虚构）\n![avatar:me.png]\n北京 · demo@example.com\n## 工作经历\n### 示例公司 | 后端工程师 | 2024–2026\n- 优化核心接口延迟 40%。\n",
    )
    .unwrap();
    fs::write(
        legacy.join("evidence.md"),
        "# 证据记录\n压测报告：P99 从 120ms 降至 72ms。\n",
    )
    .unwrap();
    fs::write(
        legacy.join("editor-settings.json"),
        r#"{"template":"engineering","paper":"letter","font_size":11.0,"pages":1}"#,
    )
    .unwrap();

    let imported = import_resume_into_library(
        &lib_root,
        &skill_dir(),
        ImportResumeRequest {
            source_path: legacy,
            title: None,
            target_role: "Backend Engineer".to_string(),
            company: String::new(),
            tags: vec!["migrated".to_string()],
            template_id: None,
            paper: None,
            archive_original: true,
        },
    )
    .unwrap();

    assert_eq!(imported.source_kind, "legacy-workspace");
    assert_eq!(imported.resume.meta.title, "顾星辰（虚构）");
    assert_eq!(imported.resume.meta.template_id, "engineering");
    assert_eq!(imported.resume.meta.paper, "letter");
    assert_eq!(imported.resume.meta.font_size, 11.0);
    assert!(imported.resume.meta.avatar.is_some());
    assert!(imported.resume.source.contains("![avatar:avatar.png]"));
    assert!(imported.resume.evidence.contains("120ms 降至 72ms"));
}

#[test]
fn import_markdown_and_pdf_extracts_text_and_archives_original_pdf() {
    let tmp = TempGuard(temp_dir("md-pdf"));
    let lib_root = tmp.0.join("library");

    // 1. Standalone Markdown file
    let md_src = repo_root().join("skills/latex-resume/assets/templates/example-en.md");
    let md_res = import_resume_into_library(
        &lib_root,
        &skill_dir(),
        ImportResumeRequest {
            source_path: md_src,
            title: Some("English Sample Import".to_string()),
            target_role: "SWE".to_string(),
            company: String::new(),
            tags: vec!["en".to_string()],
            template_id: Some("minimal".to_string()),
            paper: Some("letter".to_string()),
            archive_original: true,
        },
    )
    .unwrap();
    assert_eq!(md_res.source_kind, "markdown");
    assert_eq!(md_res.resume.meta.lang, "en");
    assert_eq!(md_res.resume.meta.template_id, "minimal");
    assert_eq!(md_res.resume.meta.paper, "letter");

    // 2. Real compiled PDF via pure-Rust hayro line extraction
    let pdf_src = repo_root().join("examples/example-zh.pdf");
    let pdf_res = import_resume_into_library(
        &lib_root,
        &skill_dir(),
        ImportResumeRequest {
            source_path: pdf_src,
            title: Some("PDF 迁移初稿".to_string()),
            target_role: "软件工程师".to_string(),
            company: String::new(),
            tags: vec!["pdf-import".to_string()],
            template_id: None,
            paper: None,
            archive_original: true,
        },
    )
    .unwrap();
    assert_eq!(pdf_res.source_kind, "pdf");
    assert!(pdf_res.resume.source.contains("# "));
    assert!(pdf_res.resume.source.contains("## "));
    assert!(pdf_res.archived_doc_id.is_some());
    let docs = list_docs(&lib_root).unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].linked_resume_ids, vec![pdf_res.resume.meta.id.clone()]);

    // 3. Reject unsupported extension
    let bad = tmp.0.join("resume.docx");
    fs::write(&bad, b"PK").unwrap();
    assert!(
        import_resume_into_library(
            &lib_root,
            &skill_dir(),
            ImportResumeRequest {
                source_path: bad,
                title: None,
                target_role: String::new(),
                company: String::new(),
                tags: vec![],
                template_id: None,
                paper: None,
                archive_original: false,
            },
        )
        .is_err()
    );
}

#[test]
fn import_blocks_avatar_path_traversal_and_falls_back_on_stale_legacy_settings() {
    let tmp = TempGuard(temp_dir("sec-fallback"));
    let lib_root = tmp.0.join("library");
    let outside_png = tmp.0.join("secret.png");
    let tiny_png: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8,
        0xCF, 0xC0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    fs::write(&outside_png, tiny_png).unwrap();

    let ws = tmp.0.join("stale-ws");
    fs::create_dir_all(&ws).unwrap();
    fs::write(
        ws.join("resume.md"),
        "# 越界测试\n![avatar:../secret.png]\n杭州 · test@example.com\n## 工作经历\n- 示例要点。\n",
    )
    .unwrap();
    fs::write(
        ws.join("editor-settings.json"),
        r#"{"template":"nonexistent-tpl","paper":"b5","font_size":99.0,"pages":1}"#,
    )
    .unwrap();

    let imported = import_resume_into_library(
        &lib_root,
        &skill_dir(),
        ImportResumeRequest {
            source_path: ws,
            title: None,
            target_role: String::new(),
            company: String::new(),
            tags: vec![],
            template_id: None,
            paper: None,
            archive_original: false,
        },
    )
    .unwrap();

    assert!(imported.resume.meta.avatar.is_none(), "traversal avatar must not be imported");
    assert_eq!(imported.resume.meta.template_id, "classic");
    assert_eq!(imported.resume.meta.paper, "a4");
    assert_eq!(imported.resume.meta.font_size, 10.5);
    assert!(imported.warnings.iter().any(|w| w.contains("越界")));
    assert!(imported.warnings.iter().any(|w| w.contains("classic")));
}
