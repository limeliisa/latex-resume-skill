use std::path::PathBuf;

use latex_resume_core::export::{ExportFormat, export_ats_text, export_standalone_html};
use latex_resume_core::templates::{PaperSize, get_template};

fn skill_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("skills/latex-resume")
}

#[test]
fn export_ats_text_strips_markup_preserves_reading_order_and_safe_links() {
    let md = r#"# 林清远
![avatar:photo.png]
邮箱：lin@example.com · [GitHub](https://github.com/example) · ![logo:rust@14] Rust

## 工作经历
### 示例科技 | 资深系统工程师 | 2023.06 - 2026.12
- 主导 **Rust** 撮合引擎重构，将 P99 延迟从 <size:11>120ms</size> 降至 34ms（-71.7%）。
- 忽略危险链接 [点此](javascript:alert(1))，保留纯文本。
"#;

    let txt = export_ats_text(md);
    assert!(txt.contains("林清远\n==="));
    assert!(!txt.contains("![avatar"));
    assert!(!txt.contains("![logo:"));
    assert!(!txt.contains("**"));
    assert!(!txt.contains("<size:"));
    assert!(txt.contains("GitHub (https://github.com/example)"));
    assert!(txt.contains("示例科技 | 资深系统工程师  [2023.06 - 2026.12]"));
    assert!(txt.contains("- 主导 Rust 撮合引擎重构"));
    assert!(!txt.contains("javascript:"));
    assert!(txt.contains("点此"));
}

#[test]
fn export_standalone_html_escapes_xss_blocks_unsafe_links_and_reflects_template_metrics() {
    let tpl = get_template(&skill_dir(), "investment-banking").unwrap();
    let md = r#"# Jane <script>alert(1)</script> Doe
[Portfolio](https://example.org/jane) · [Wiki](https://en.wikipedia.org/wiki/Rust_\(programming_language\)) · [Evil](javascript:alert(2))

## Experience
### Acme Capital | Associate | 2024 - Present
- Built **automated** risk reports cutting runtime by <size:11>45%</size> & saving $2M.
"#;

    let html = export_standalone_html(md, &tpl, PaperSize::Letter);
    assert!(html.starts_with("<!DOCTYPE html>\n<html lang=\"en\">"));
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(!html.contains("<script>alert(1)</script>"));
    assert!(html.contains("href=\"https://example.org/jane\""));
    assert!(html.contains("href=\"https://en.wikipedia.org/wiki/Rust_(programming_language)\""));
    assert!(!html.contains("javascript:alert(2)"));
    assert!(html.contains("<strong>automated</strong>"));
    assert!(html.contains("size: letter;"));
    assert!(html.contains(&tpl.layout.colors.stronggray));
    assert!(html.contains("TeX Gyre Termes"));

    let zh_html = export_standalone_html("# 林清远\n## 教育背景\n- 计算机科学", &tpl, PaperSize::A4);
    assert!(zh_html.contains("<html lang=\"zh-CN\">"));
}

#[test]
fn export_format_parser_accepts_aliases_and_rejects_unknown() {
    assert_eq!(ExportFormat::parse("txt").unwrap(), ExportFormat::Txt);
    assert_eq!(ExportFormat::parse("ATS").unwrap(), ExportFormat::Txt);
    assert_eq!(ExportFormat::parse("html").unwrap(), ExportFormat::Html);
    assert!(ExportFormat::parse("docx").is_err());
}
