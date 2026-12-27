use latex_resume_core::ats::{analyze_ats_match, is_quantified_bullet};

#[test]
fn bilingual_ats_match_preserves_tech_symbols_aliases_and_zh_phrases() {
    let resume = r#"# 林知遥（虚构示例）
杭州 · example@example.com
## 工作经历
### 星澜实验室 | 高级后端工程师 | 2024.07–2026.09
- 使用 **Rust** 和 **C++** 重构分布式系统检索服务，部署在 Kubernetes 集群上，P99 延迟降低 38%，峰值支撑 12k QPS。
- 设计基于 PostgreSQL 与 Node.js 的微服务指标看板，排查瓶颈并完成性能优化，节省 25% 机器成本。
## 教育经历
### 明川学院 | 计算机科学学士 | 2020.09–2024.06
- 负责校内搜索引擎社团日常维护工作。
"#;

    let jd = r#"岗位职责：
1. 负责核心分布式系统与微服务架构设计及性能优化。
2. 熟练使用 Rust、C++、K8s、Postgres、Node.js 与 Kafka、Redis 进行高并发服务开发。
3. 具备 gRPC 与云原生可观测性经验优先。
"#;

    let report = analyze_ats_match(resume, jd, Some(30));
    assert!(report.jd_provided);
    assert!(report.overall_score >= 55 && report.overall_score <= 100);
    assert_eq!(report.bullet_count, 3);
    assert_eq!(report.quantified_bullet_count, 2);

    let matched_terms: Vec<&str> = report
        .matched_keywords
        .iter()
        .map(|k| k.canonical.as_str())
        .collect();
    let missing_terms: Vec<&str> = report
        .missing_keywords
        .iter()
        .map(|k| k.canonical.as_str())
        .collect();

    assert!(matched_terms.contains(&"rust"), "expected rust matched: {matched_terms:?}");
    assert!(matched_terms.contains(&"c++"), "expected c++ matched: {matched_terms:?}");
    assert!(
        matched_terms.contains(&"kubernetes"),
        "expected k8s->kubernetes alias matched: {matched_terms:?}"
    );
    assert!(
        matched_terms.contains(&"postgresql"),
        "expected postgres->postgresql alias matched: {matched_terms:?}"
    );
    assert!(
        matched_terms.contains(&"分布式系统"),
        "expected Chinese phrase 分布式系统 matched: {matched_terms:?}"
    );
    assert!(missing_terms.contains(&"kafka"), "expected kafka missing: {missing_terms:?}");
    assert!(missing_terms.contains(&"redis"), "expected redis missing: {missing_terms:?}");
    assert!(missing_terms.contains(&"grpc"), "expected grpc missing: {missing_terms:?}");
}

#[test]
fn quantified_bullet_ignores_standalone_year_ranges() {
    assert!(!is_quantified_bullet("2024–2026 期间负责内部文档整理与代码审查。"));
    assert!(!is_quantified_bullet("Participated in 2025 sprint planning and architecture review."));
    assert!(is_quantified_bullet("Reduced P99 tail latency by 42% at 15k QPS."));
    assert!(is_quantified_bullet("将构建耗时缩短 3.5 倍，覆盖 120 个自动化场景。"));
    assert!(is_quantified_bullet("沉淀 20 套声明式模板，将编译排查时间从 15 分钟压缩到 8 秒。"));
    assert!(is_quantified_bullet("核对 48 份样本并拦截 6 类常见排版溢出。"));
    assert!(is_quantified_bullet("Saved $45k annual cloud compute spend."));
}

#[test]
fn empty_jd_still_scores_resume_quality_cleanly() {
    let resume = r#"# Alex Lin
Seattle · alex@example.com
## Experience
### Example Lab | Engineer | 2024–2026
- Cut cold-start latency by 60% across 20 templates.
- Built 40 deterministic regression checks.
## Education
### Example University | B.S. CS | 2020–2024
- Coursework in compilers and distributed systems.
"#;
    let report = analyze_ats_match(resume, "   ", None);
    assert!(!report.jd_provided);
    assert_eq!(report.keyword_score, 0);
    assert_eq!(report.total_jd_keywords, 0);
    assert!(report.overall_score >= 60);
    assert!(report.suggestions.iter().any(|s| s.contains("JD")));
}
