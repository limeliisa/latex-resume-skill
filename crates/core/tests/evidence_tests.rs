use latex_resume_core::evidence::audit_evidence_claims;

#[test]
fn evidence_audit_cross_references_metrics_and_ignores_markup_and_years() {
    let resume = r#"# 林知遥
杭州 · demo@example.com
## 工作经历
### 星澜实验室 | 后端工程师 | 2024.07–2026.09
- 使用 ![logo:github@14] <size:11>Rust</size> 重构检索链路，P99 延迟降低 38\%，峰值支撑 12,000 QPS。
- 将批处理吞吐提升 3.5 倍，并将构建耗时缩短 45 秒。
- 负责 2025 年平台迁移与日常代码评审。
"#;

    let evidence = r#"# STAR 证据台账
- 压测报告 2026-08：重构后 P99 延迟下降 38 %，压测峰值 12000 QPS。
- 吞吐对比：批处理由 100 提升至 350（约 3.5倍）。
"#;

    let report = audit_evidence_claims(resume, evidence);
    assert!(report.evidence_provided);
    assert_eq!(report.placeholders.len(), 0);
    // 38%, 12,000 QPS, 3.5 倍 are backed; 45 秒 is unbacked; @14 / <size:11> / 2025 must NOT be counted
    assert_eq!(report.total_claims, 4, "claims: backed={:?} unbacked={:?}", report.backed_list, report.unbacked_claims);
    assert_eq!(report.backed_claims, 3);
    assert_eq!(report.unbacked_claims.len(), 1);
    assert!(report.unbacked_claims[0].metric.contains("45"));
}

#[test]
fn evidence_audit_detects_placeholders_with_line_numbers() {
    let resume = r#"# 测试候选人
上海
## 项目经历
### 示例项目 | 负责人 | 2025–2026
- 优化核心链路，延迟降低 XX%（待确认）。
- TODO: 补充压测规模数据。
"#;
    let report = audit_evidence_claims(resume, "");
    assert!(!report.evidence_provided);
    assert_eq!(report.placeholders.len(), 2);
    assert_eq!(report.placeholders[0].line, 5);
    assert_eq!(report.placeholders[1].line, 6);

    // Ensure ASCII word-boundary check avoids false positives inside regular words
    let clean_en = "# Candidate\nSeattle\n## Experience\n### Lab | Engineer | 2025\n- Built mastodon federation client and autodox generator.\n";
    let clean_report = audit_evidence_claims(clean_en, "");
    assert_eq!(clean_report.placeholders.len(), 0);
}
