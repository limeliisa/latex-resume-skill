use std::collections::HashSet;
use std::path::PathBuf;

use latex_resume_core::markdown::lint_markdown;
use latex_resume_core::redact::{RedactionOptions, redact_resume_markdown};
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
fn redact_masks_emails_phones_avatar_name_and_custom_terms_without_touching_dates_or_metrics() {
    let md = r#"# 张三丰
![avatar:headshot.jpg]
手机：+86 138-0013-8000 · 备用：13912345678 · 邮箱：[zhang@secret.com](mailto:zhang@secret.com) · backup@corp.io

## 工作经历
### 星辰机密科技 | 架构师 | 2022.06 - 2026.12
- 主导系统重构，峰值支撑 12000 QPS，P99 延迟降低 45.5%。
- 联系热线 (415) 555-0192，在星辰机密科技获得年度突破奖。
"#;

    let report = redact_resume_markdown(
        md,
        &RedactionOptions {
            mask_name: true,
            mask_avatar: true,
            mask_emails: true,
            mask_phones: true,
            custom_terms: vec!["星辰机密科技".to_string()],
        },
    );

    assert!(report.name_redacted);
    assert!(report.avatar_removed);
    assert_eq!(report.emails_redacted, 2);
    assert_eq!(report.phones_redacted, 3);
    assert_eq!(report.custom_redactions, 2);
    assert_eq!(report.total_redactions, 9);

    let out = &report.redacted_markdown;
    assert!(out.starts_with("# REDACTED_CANDIDATE\n"));
    assert!(!out.contains("![avatar:"));
    assert!(!out.contains("张三丰"));
    assert!(!out.contains("138-0013-8000"));
    assert!(!out.contains("13912345678"));
    assert!(!out.contains("555-0192"));
    assert!(!out.contains("zhang@secret.com"));
    assert!(!out.contains("backup@corp.io"));
    assert!(!out.contains("星辰机密科技"));
    assert!(out.contains("REDACTED_EMAIL"));
    assert!(out.contains("REDACTED_PHONE"));
    assert!(out.contains("REDACTED"));

    // Preserve dates and quantitative metrics intact
    assert!(out.contains("2022.06 - 2026.12"));
    assert!(out.contains("12000 QPS"));
    assert!(out.contains("45.5%"));

    // Redacted Markdown MUST remain 100% valid compilable resume syntax
    let tpl = get_template(&skill_dir(), "classic").unwrap();
    let lint = lint_markdown(out, &tpl, 10.5, PaperSize::A4, &HashSet::new());
    assert!(
        lint.valid,
        "redacted markdown failed lint_markdown: {:?}",
        lint.errors
    );

    // Serialized report must not leak secret terms anywhere
    let json = serde_json::to_string(&report).unwrap();
    assert!(!json.contains("zhang@secret.com"));
    assert!(!json.contains("13912345678"));
}

#[test]
fn redact_respects_disabled_flags_and_case_insensitive_ascii_custom_terms() {
    let md = "# Alice Smith\nContact: alice@example.com\nWorked at SecretCorp and SECRETCORP.\n";
    let report = redact_resume_markdown(
        md,
        &RedactionOptions {
            mask_name: false,
            mask_avatar: false,
            mask_emails: false,
            mask_phones: false,
            custom_terms: vec!["SecretCorp".to_string()],
        },
    );

    assert!(!report.name_redacted);
    assert_eq!(report.emails_redacted, 0);
    assert_eq!(report.custom_redactions, 2);
    assert!(report.redacted_markdown.contains("# Alice Smith"));
    assert!(report.redacted_markdown.contains("alice@example.com"));
    assert!(!report.redacted_markdown.to_lowercase().contains("secretcorp"));
}
