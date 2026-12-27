//! Pure-Rust offline bilingual (Chinese + English) JD keyword and ATS match analyzer.
//!
//! Compares a resume Markdown source against an optional Job Description (JD) without
//! external NLP dependencies or network calls, returning deterministic keyword coverage,
//! quantified-bullet metrics, structural diagnostics, and evidence-grounded suggestions.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

const DEFAULT_TOP_KEYWORDS: usize = 30;

const EN_STOPWORDS: &[&str] = &[
    "a", "about", "above", "across", "after", "all", "also", "am", "an", "and", "any", "are",
    "as", "at", "be", "because", "been", "being", "between", "both", "build", "building", "but",
    "by", "can", "candidate", "code", "collaborate", "collaboration", "communication", "company",
    "computer", "core", "create", "data", "degree", "deliver", "description", "design", "develop",
    "developer", "development", "do", "does", "drive", "during", "each", "engineer", "engineering",
    "environment", "etc", "excellent", "experience", "experienced", "familiar", "familiarity",
    "for", "from", "good", "great", "have", "having", "help", "high", "ideal", "if", "in",
    "including", "industry", "into", "is", "it", "its", "job", "join", "knowledge", "large",
    "lead", "like", "looking", "make", "may", "more", "most", "must", "need", "new", "not", "of",
    "on", "one", "or", "other", "our", "out", "over", "own", "plus", "position", "preferred",
    "problem", "product", "production", "proficient", "project", "projects", "proven",
    "qualifications", "quality", "related", "requirements", "required", "responsibilities",
    "role", "scale", "science", "senior", "service", "services", "should", "skill", "skills",
    "software", "solutions", "solving", "some", "strong", "such", "support", "system", "systems",
    "team", "teams", "technical", "technologies", "technology", "that", "the", "their", "them",
    "these", "they", "this", "through", "to", "tools", "understanding", "up", "use", "used",
    "using", "very", "we", "well", "what", "when", "where", "which", "who", "will", "with",
    "within", "work", "working", "world", "write", "writing", "year", "years", "you", "your",
];

/// Canonical alias groups so e.g. "k8s" matches "kubernetes" and "golang" matches "go".
const ALIAS_GROUPS: &[&[&str]] = &[
    &["k8s", "kubernetes"],
    &["ts", "typescript"],
    &["js", "javascript"],
    &["pg", "postgres", "postgresql"],
    &["golang", "go"],
    &["py", "python"],
    &["cpp", "c++"],
    &["csharp", "c#"],
    &["ml", "machine-learning"],
    &["dl", "deep-learning"],
    &["llm", "llms"],
    &["ci/cd", "cicd"],
    &["node", "node.js", "nodejs"],
    &["react", "react.js", "reactjs"],
    &["vue", "vue.js", "vuejs"],
    &["next.js", "nextjs"],
    &["mysql", "mariadb"],
];

/// High-signal Chinese technical/domain terms extracted intact before generic segmentation.
const ZH_DOMAIN_TERMS: &[&str] = &[
    "分布式系统",
    "分布式存储",
    "分布式计算",
    "高性能计算",
    "自然语言处理",
    "计算机视觉",
    "强化学习",
    "机器学习",
    "深度学习",
    "大语言模型",
    "大模型",
    "推荐系统",
    "搜索引擎",
    "量化交易",
    "量化研究",
    "量化开发",
    "高频交易",
    "风险控制",
    "资产管理",
    "投资研究",
    "微服务",
    "高并发",
    "高可用",
    "低延迟",
    "性能优化",
    "系统架构",
    "后端架构",
    "前端架构",
    "云原生",
    "可观测性",
    "容器编排",
    "数据库",
    "数据仓库",
    "实时计算",
    "离线数仓",
    "消息队列",
    "操作系统",
    "编译原理",
    "计算机网络",
    "自动化测试",
    "持续集成",
    "信息安全",
    "知识图谱",
    "多模态",
    "工程化",
    "架构设计",
];

/// High-frequency Chinese functional/boilerplate chunks split out of JD sentences.
const ZH_DELIMITERS: &[&str] = &[
    "岗位职责",
    "职位描述",
    "任职要求",
    "职位要求",
    "加分项",
    "基本要求",
    "优先考虑",
    "工作职责",
    "工作内容",
    "我们希望你",
    "你将负责",
    "本科及以上",
    "硕士及以上",
    "相关经验",
    "工作经验",
    "开发经验",
    "项目经验",
    "年以上",
    "核心",
    "优先",
    "负责",
    "参与",
    "主导",
    "熟悉",
    "精通",
    "掌握",
    "了解",
    "具备",
    "拥有",
    "具有",
    "能够",
    "可以",
    "需要",
    "进行",
    "实现",
    "完成",
    "推进",
    "协作",
    "沟通",
    "良好",
    "优秀",
    "扎实",
    "较强",
    "深入",
    "熟练",
    "使用",
    "基于",
    "以及",
    "并且",
    "或者",
    "包括",
    "以上",
    "相关",
    "经验",
    "能力",
    "技术",
    "业务",
    "团队",
    "公司",
    "岗位",
    "要求",
    "职责",
    "学历",
    "专业",
    "设计",
    "开发",
    "计算机",
];

const ZH_SINGLE_STOPS: &[char] = &[
    '的', '了', '和', '与', '及', '在', '对', '为', '有', '等', '或', '以', '可', '能', '并',
    '将', '按', '从', '到', '中', '上', '下', '内', '外', '向', '把', '被', '给', '让', '使',
    '由', '于', '而', '且', '但', '如', '若', '则', '就', '都', '也', '还', '很', '更', '最',
    '多', '少', '大', '小', '高', '低', '新', '老', '好', '快', '慢',
];

const QUANT_UNITS: &[&str] = &[
    "%", "％", "倍", "万", "亿", "千", "余", "ms", "us", "μs", "ns", "s", "sec", "qps", "tps",
    "rps", "fps", "gb", "mb", "tb", "pb", "kb", "k", "m", "b", "x", "×", "项", "个", "篇", "人",
    "家", "台", "次", "套", "份", "条", "笔", "类", "种", "页", "例", "分钟", "小时", "秒", "天",
    "周", "月", "元", "刀", "$", "¥", "p99", "p95", "p50", "sla", "roi", "ctr", "cvr", "auc", "f1",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeywordHit {
    pub term: String,
    pub canonical: String,
    pub jd_count: usize,
    pub resume_count: usize,
    pub weight: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtsMatchReport {
    pub jd_provided: bool,
    pub overall_score: u8,
    pub keyword_score: u8,
    pub quantified_ratio: f64,
    pub total_jd_keywords: usize,
    pub matched_count: usize,
    pub missing_count: usize,
    pub bullet_count: usize,
    pub quantified_bullet_count: usize,
    pub section_count: usize,
    pub section_titles: Vec<String>,
    pub char_count: usize,
    pub matched_keywords: Vec<KeywordHit>,
    pub missing_keywords: Vec<KeywordHit>,
    pub suggestions: Vec<String>,
}

fn canonicalize_en(raw_lower: &str) -> String {
    for group in ALIAS_GROUPS {
        if group.contains(&raw_lower) {
            // Use the most descriptive (longest or second) canonical form in the group
            let best = group
                .iter()
                .max_by_key(|s| s.len())
                .copied()
                .unwrap_or(raw_lower);
            return best.to_string();
        }
    }
    raw_lower.to_string()
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF)
}

fn is_en_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '.' | '-' | '/' | '_')
}

fn trim_en_edges(s: &str) -> &str {
    s.trim_matches(|c: char| matches!(c, '.' | '-' | '/' | '_'))
}

fn extract_en_tokens(text: &str) -> Vec<(String, String, usize)> {
    let stopwords: HashSet<&str> = EN_STOPWORDS.iter().copied().collect();
    let mut out = Vec::new();
    let mut current = String::new();

    let flush = |buf: &mut String, out: &mut Vec<(String, String, usize)>| {
        if buf.is_empty() {
            return;
        }
        let trimmed = trim_en_edges(buf);
        if trimmed.len() >= 2 && trimmed.chars().any(|c| c.is_ascii_alphabetic()) {
            let lower = trimmed.to_ascii_lowercase();
            // Skip URL fragments and pure hex/version strings
            let is_urlish = lower.starts_with("http")
                || lower.starts_with("www.")
                || lower.ends_with(".com")
                || lower.ends_with(".org")
                || lower.ends_with(".io");
            if !is_urlish && !stopwords.contains(lower.as_str()) {
                let canonical = canonicalize_en(&lower);
                if !stopwords.contains(canonical.as_str()) {
                    // Technical terms with uppercase/symbols get weight 2
                    let has_special = trimmed.chars().any(|c| matches!(c, '+' | '#' | '.' | '/'))
                        || trimmed.chars().skip(1).any(|c| c.is_ascii_uppercase())
                        || trimmed.chars().all(|c| !c.is_ascii_lowercase());
                    let weight = if has_special { 2 } else { 1 };
                    out.push((trimmed.to_string(), canonical, weight));
                }
            }
        }
        buf.clear();
    };

    for ch in text.chars() {
        if is_en_token_char(ch) {
            current.push(ch);
        } else {
            flush(&mut current, &mut out);
        }
    }
    flush(&mut current, &mut out);
    out
}

fn extract_zh_phrases(text: &str) -> Vec<(String, String, usize)> {
    let mut out = Vec::new();
    let mut residual = String::with_capacity(text.len());
    for ch in text.chars() {
        if is_cjk(ch) {
            residual.push(ch);
        } else {
            residual.push('\n');
        }
    }

    // 1. Extract known multi-char domain phrases intact first (longest first)
    for term in ZH_DOMAIN_TERMS {
        let hits = residual.matches(term).count();
        if hits > 0 {
            for _ in 0..hits {
                out.push(((*term).to_string(), (*term).to_string(), 2));
            }
            residual = residual.replace(term, "\n");
        }
    }

    // 2. Replace boilerplate Chinese JD delimiters with newlines
    for delim in ZH_DELIMITERS {
        residual = residual.replace(delim, "\n");
    }

    for raw_chunk in residual.split('\n') {
        let mut piece = String::new();
        for ch in raw_chunk.chars() {
            if ZH_SINGLE_STOPS.contains(&ch) {
                emit_zh_piece(&piece, &mut out);
                piece.clear();
            } else {
                piece.push(ch);
            }
        }
        emit_zh_piece(&piece, &mut out);
    }
    out
}

fn emit_zh_piece(piece: &str, out: &mut Vec<(String, String, usize)>) {
    let chars: Vec<char> = piece.chars().collect();
    if chars.len() < 2 || chars.len() > 8 {
        return;
    }
    let s: String = chars.iter().collect();
    out.push((s.clone(), s, 1));
}

fn strip_inline_markup(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &raw[i..];
        if rest.starts_with("![avatar:")
            && let Some(end) = rest.find(']')
        {
            i += end + 1;
            continue;
        }
        if rest.starts_with("![logo:")
            && let Some(end) = rest.find(']')
        {
            let inner = &rest[7..end];
            let id = inner.split('@').next().unwrap_or("");
            out.push(' ');
            out.push_str(id);
            out.push(' ');
            i += end + 1;
            continue;
        }
        if rest.starts_with("<size:")
            && let Some(gt) = rest.find('>')
        {
            i += gt + 1;
            continue;
        }
        if rest.starts_with("</size>") {
            i += 7;
            continue;
        }
        if rest.starts_with("**") {
            i += 2;
            continue;
        }
        if rest.starts_with('[')
            && let Some(mid) = rest.find("](")
            && let Some(close) = rest[mid + 2..].find(')')
        {
            let label = &rest[1..mid];
            out.push_str(&strip_inline_markup(label));
            i += mid + 2 + close + 1;
            continue;
        }
        if rest.starts_with('\\')
            && let Some(next_ch) = rest[1..].chars().next()
        {
            out.push(next_ch);
            i += 1 + next_ch.len_utf8();
            continue;
        }
        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

/// Returns true if a bullet contains a meaningful quantitative metric (e.g. `35%`, `10k QPS`, `3x`, `120 个场景`)
/// while ignoring standalone calendar years like `2024–2026` or `2025.09`.
pub fn is_quantified_bullet(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < len && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == ',') {
                i += 1;
            }
            let num_str: String = chars[start..i].iter().collect();
            let clean_num = num_str.replace(',', "");

            // Skip bare 4-digit years (1990..=2035) unless directly followed by a metric unit
            let is_year = clean_num.len() == 4
                && clean_num
                    .parse::<u32>()
                    .map(|y| (1990..=2035).contains(&y))
                    .unwrap_or(false);

            // Check characters right before (currency / P99 / Top) and right after (unit)
            let before_str: String = chars[start.saturating_sub(4)..start].iter().collect();
            let after_start = i;
            let mut after_skip = after_start;
            while after_skip < len && chars[after_skip].is_whitespace() {
                after_skip += 1;
            }
            let after_slice: String = chars[after_skip..(after_skip + 6).min(len)]
                .iter()
                .collect();

            if before_str.ends_with('$')
                || before_str.ends_with('¥')
                || before_str.ends_with("top")
                || before_str.ends_with("top ")
            {
                return true;
            }

            let matched_unit = QUANT_UNITS.iter().any(|u| {
                if !after_slice.starts_with(u) {
                    return false;
                }
                // For pure ASCII alphabetic units (e.g. "k", "m", "s", "x"), require a token boundary
                if u.chars().all(|c| c.is_ascii_alphabetic()) {
                    let next_char = after_slice[u.len()..].chars().next();
                    !next_char.map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
                } else {
                    true
                }
            });

            if matched_unit && (!is_year || after_slice.starts_with('%') || after_slice.starts_with('％')) {
                return true;
            }
            if !is_year && clean_num.contains('.') && after_slice.starts_with('万') {
                return true;
            }
            // Non-year integer/decimal counts preceded by impact verbs or followed by English count nouns (e.g. "Built 40 checks", "across 20 templates")
            if !is_year
                && after_skip > after_start
                && let Some(first_word_ch) = after_slice.chars().next()
                && first_word_ch.is_ascii_alphabetic()
                && !after_slice.starts_with("jan")
                && !after_slice.starts_with("feb")
                && !after_slice.starts_with("mar")
                && !after_slice.starts_with("apr")
                && !after_slice.starts_with("may")
                && !after_slice.starts_with("jun")
                && !after_slice.starts_with("jul")
                && !after_slice.starts_with("aug")
                && !after_slice.starts_with("sep")
                && !after_slice.starts_with("oct")
                && !after_slice.starts_with("nov")
                && !after_slice.starts_with("dec")
                && !after_slice.starts_with("year")
                && !after_slice.starts_with("yr")
            {
                return true;
            }
        } else {
            i += 1;
        }
    }

    false
}

struct ResumeTextExtract {
    plain_text: String,
    bullets: Vec<String>,
    section_titles: Vec<String>,
}

fn extract_resume_structure(source: &str) -> ResumeTextExtract {
    let mut plain_text = String::with_capacity(source.len());
    let mut bullets = Vec::new();
    let mut section_titles = Vec::new();

    for raw_line in source.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with("![avatar:") {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("### ") {
            let cleaned = strip_inline_markup(rest).replace('|', " ");
            plain_text.push_str(&cleaned);
            plain_text.push('\n');
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            let cleaned = strip_inline_markup(rest).trim().to_string();
            if !cleaned.is_empty() {
                section_titles.push(cleaned.clone());
            }
            plain_text.push_str(&cleaned);
            plain_text.push('\n');
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            let cleaned = strip_inline_markup(rest);
            plain_text.push_str(&cleaned);
            plain_text.push('\n');
        } else if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            let cleaned = strip_inline_markup(rest).trim().to_string();
            if !cleaned.is_empty() {
                bullets.push(cleaned.clone());
                plain_text.push_str(&cleaned);
                plain_text.push('\n');
            }
        } else {
            let cleaned = strip_inline_markup(trimmed);
            plain_text.push_str(&cleaned);
            plain_text.push('\n');
        }
    }

    ResumeTextExtract {
        plain_text,
        bullets,
        section_titles,
    }
}

/// Analyze how well a resume matches a target Job Description (JD) and evaluate
/// quantitative bullet density and structural completeness.
pub fn analyze_ats_match(
    resume_markdown: &str,
    jd_text: &str,
    top_k: Option<usize>,
) -> AtsMatchReport {
    let limit = top_k.unwrap_or(DEFAULT_TOP_KEYWORDS).clamp(5, 100);
    let extracted = extract_resume_structure(resume_markdown);
    let resume_plain = &extracted.plain_text;
    let resume_lower = resume_plain.to_ascii_lowercase();

    let bullet_count = extracted.bullets.len();
    let quantified_bullet_count = extracted
        .bullets
        .iter()
        .filter(|b| is_quantified_bullet(b))
        .count();
    let quantified_ratio = if bullet_count == 0 {
        0.0
    } else {
        (quantified_bullet_count as f64 / bullet_count as f64 * 1000.0).round() / 1000.0
    };
    let char_count = resume_plain.chars().filter(|c| !c.is_whitespace()).count();
    let section_count = extracted.section_titles.len();

    // Count resume canonical tokens
    let mut resume_counts: HashMap<String, usize> = HashMap::new();
    for (_, canonical, _) in extract_en_tokens(resume_plain) {
        *resume_counts.entry(canonical).or_insert(0) += 1;
    }
    for (_, canonical, _) in extract_zh_phrases(resume_plain) {
        *resume_counts.entry(canonical).or_insert(0) += 1;
    }

    // Aggregate JD tokens
    let jd_trimmed = jd_text.trim();
    let mut jd_map: BTreeMap<String, (String, usize, usize)> = BTreeMap::new();
    if !jd_trimmed.is_empty() {
        for (display, canonical, weight) in extract_en_tokens(jd_trimmed) {
            let entry = jd_map
                .entry(canonical)
                .or_insert_with(|| (display.clone(), 0, weight));
            entry.1 += 1;
            entry.2 = entry.2.max(weight);
            // Prefer display form with uppercase letters (e.g. "Rust" over "rust")
            if display.chars().any(|c| c.is_ascii_uppercase())
                && !entry.0.chars().any(|c| c.is_ascii_uppercase())
            {
                entry.0 = display;
            }
        }
        for (display, canonical, weight) in extract_zh_phrases(jd_trimmed) {
            let entry = jd_map
                .entry(canonical)
                .or_insert_with(|| (display.clone(), 0, weight));
            entry.1 += 1;
            entry.2 = entry.2.max(weight);
        }
    }

    let jd_provided = !jd_map.is_empty();

    // Rank JD keywords deterministically by (jd_count * weight, weight, canonical)
    let mut ranked: Vec<(String, String, usize, usize)> = jd_map
        .into_iter()
        .map(|(canonical, (display, count, weight))| (display, canonical, count, weight))
        .collect();
    ranked.sort_by(|a, b| {
        (b.2 * b.3)
            .cmp(&(a.2 * a.3))
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| a.1.cmp(&b.1))
    });
    ranked.truncate(limit);

    let mut matched_keywords = Vec::new();
    let mut missing_keywords = Vec::new();
    let mut total_weight: usize = 0;
    let mut matched_weight: usize = 0;

    for (term, canonical, jd_count, weight) in ranked {
        let mut r_count = *resume_counts.get(&canonical).unwrap_or(&0);
        // For Chinese phrases, also allow direct substring match in resume text
        if r_count == 0 && canonical.chars().any(is_cjk) {
            r_count = resume_plain.matches(&canonical).count();
        } else if r_count == 0 && canonical.contains('-') {
            let spaced = canonical.replace('-', " ");
            r_count = resume_lower.matches(&spaced).count();
        }

        let item_weight = jd_count.min(3) * weight;
        total_weight += item_weight;
        let hit = KeywordHit {
            term,
            canonical,
            jd_count,
            resume_count: r_count,
            weight,
        };
        if r_count > 0 {
            matched_weight += item_weight;
            matched_keywords.push(hit);
        } else {
            missing_keywords.push(hit);
        }
    }

    let keyword_score = if total_weight == 0 {
        0
    } else {
        ((matched_weight as f64 / total_weight as f64) * 100.0).round().clamp(0.0, 100.0) as u8
    };

    // Structural score (sections >= 2 and bullets >= 3)
    let structure_score = match (section_count >= 2, bullet_count >= 3) {
        (true, true) => 100.0,
        (true, false) | (false, true) => 60.0,
        (false, false) => 20.0,
    };
    let quant_score = (quantified_ratio / 0.6).min(1.0) * 100.0;

    let overall_score = if jd_provided {
        (keyword_score as f64 * 0.70 + quant_score * 0.20 + structure_score * 0.10)
            .round()
            .clamp(0.0, 100.0) as u8
    } else {
        (quant_score * 0.65 + structure_score * 0.35)
            .round()
            .clamp(0.0, 100.0) as u8
    };

    let mut suggestions = Vec::new();
    if !jd_provided {
        suggestions.push(
            "尚未提供目标岗位 JD；粘贴目标 JD 后可计算中英双语关键词覆盖率与缺失核心词。".to_string(),
        );
    } else if !missing_keywords.is_empty() {
        let preview: Vec<&str> = missing_keywords
            .iter()
            .take(5)
            .map(|k| k.term.as_str())
            .collect();
        suggestions.push(format!(
            "JD 中出现但简历未提及的高频词：{}（仅在确有真实经历时补充，切勿编造）。",
            preview.join("、")
        ));
    }
    if bullet_count > 0 && quantified_ratio < 0.4 {
        suggestions.push(format!(
            "当前共 {bullet_count} 条经历要点，其中 {quantified_bullet_count} 条含可核验量化指标（{:.0}%）；建议优先为代表项目补充真实延迟/吞吐/成本/规模指标。",
            quantified_ratio * 100.0
        ));
    }
    if section_count < 2 {
        suggestions.push("简历章节较少，建议包含核心经历（工作/项目）与教育/技能等完整结构。".to_string());
    }
    if suggestions.is_empty() {
        suggestions.push("关键词覆盖、量化成果占比与章节结构均衡，可直接结合 PDF 逐页视觉检查。".to_string());
    }

    AtsMatchReport {
        jd_provided,
        overall_score,
        keyword_score,
        quantified_ratio,
        total_jd_keywords: matched_keywords.len() + missing_keywords.len(),
        matched_count: matched_keywords.len(),
        missing_count: missing_keywords.len(),
        bullet_count,
        quantified_bullet_count,
        section_count,
        section_titles: extracted.section_titles,
        char_count,
        matched_keywords,
        missing_keywords,
        suggestions,
    }
}
