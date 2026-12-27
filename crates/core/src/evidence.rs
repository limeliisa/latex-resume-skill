//! Pure-Rust evidence cross-reference and metric claim auditor.
//!
//! Scans resume Markdown bullets for quantitative metrics (`38%`, `12k QPS`, `3.5 倍`, `$45k`, etc.)
//! and explicit unconfirmed placeholders (`TODO`, `TBD`, `待确认`, `XX%`), then cross-checks each
//! claim against `evidence.md` to support fact-first, zero-fabrication resume writing.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

const PLACEHOLDER_MARKERS: &[&str] = &[
    "todo",
    "tbd",
    "fixme",
    "xxx",
    "xx%",
    "待确认",
    "待补充",
    "待填",
    "待核对",
    "[未确认]",
];

const METRIC_UNITS: &[&str] = &[
    "%", "％", "倍", "万", "亿", "千", "ms", "us", "μs", "ns", "qps", "tps", "rps", "fps", "gb",
    "mb", "tb", "pb", "kb", "k", "m", "b", "x", "×", "项", "个", "篇", "人", "台", "次", "套",
    "份", "条", "笔", "分钟", "小时", "秒", "元", "刀",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MetricClaim {
    pub line: usize,
    pub metric: String,
    pub number_key: String,
    pub context: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlaceholderHit {
    pub line: usize,
    pub marker: String,
    pub context: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceAuditReport {
    pub evidence_provided: bool,
    pub total_claims: usize,
    pub backed_claims: usize,
    pub coverage_ratio: f64,
    pub backed_list: Vec<MetricClaim>,
    pub unbacked_claims: Vec<MetricClaim>,
    pub placeholders: Vec<PlaceholderHit>,
}

fn strip_non_prose_markup(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        if (rest.starts_with("![logo:") || rest.starts_with("![avatar:"))
            && let Some(end) = rest.find(']')
        {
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
            out.push_str(&strip_non_prose_markup(&rest[1..mid]));
            i += mid + 2 + close + 1;
            continue;
        }
        if rest.starts_with(r"\%") {
            out.push('%');
            i += 2;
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

fn normalize_for_lookup(text: &str) -> String {
    text.replace('％', "%")
        .replace(',', "")
        .replace(r"\%", "%")
        .to_ascii_lowercase()
}

fn extract_line_metrics(line_no: usize, cleaned: &str) -> Vec<MetricClaim> {
    let chars: Vec<char> = cleaned.chars().collect();
    let len = chars.len();
    let mut claims = Vec::new();
    let mut seen_on_line = HashSet::new();
    let mut i = 0;

    while i < len {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < len && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == ',') {
                i += 1;
            }
            let raw_num: String = chars[start..i].iter().collect();
            let clean_num = raw_num.replace(',', "");
            if clean_num.is_empty() || clean_num.ends_with('.') || clean_num.starts_with('.') {
                continue;
            }

            let is_year = clean_num.len() == 4
                && clean_num
                    .parse::<u32>()
                    .map(|y| (1990..=2035).contains(&y))
                    .unwrap_or(false);

            let has_currency_prefix = start > 0 && matches!(chars[start - 1], '$' | '¥');

            let mut after_ws = i;
            while after_ws < len && chars[after_ws].is_whitespace() {
                after_ws += 1;
            }
            let tail_lower: String = chars[after_ws..(after_ws + 8).min(len)]
                .iter()
                .collect::<String>()
                .to_ascii_lowercase();

            let matched_unit = METRIC_UNITS.iter().find(|u| {
                if !tail_lower.starts_with(**u) {
                    return false;
                }
                if u.chars().all(|c| c.is_ascii_alphabetic()) {
                    let next_ch = tail_lower[u.len()..].chars().next();
                    !next_ch.map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
                } else {
                    true
                }
            });

            if let Some(unit) = matched_unit {
                if is_year && *unit != "%" && *unit != "％" {
                    continue;
                }
                let unit_char_len = unit.chars().count();
                let original_unit: String = chars[after_ws..(after_ws + unit_char_len).min(len)]
                    .iter()
                    .collect();
                let prefix = if has_currency_prefix {
                    chars[start - 1].to_string()
                } else {
                    String::new()
                };
                let gap = if after_ws > i { " " } else { "" };
                let metric = format!("{prefix}{raw_num}{gap}{original_unit}");
                if seen_on_line.insert(metric.clone()) {
                    claims.push(MetricClaim {
                        line: line_no,
                        metric,
                        number_key: clean_num,
                        context: cleaned.chars().take(90).collect(),
                    });
                }
            } else if has_currency_prefix && !is_year {
                let metric = format!("{}{}", chars[start - 1], raw_num);
                if seen_on_line.insert(metric.clone()) {
                    claims.push(MetricClaim {
                        line: line_no,
                        metric,
                        number_key: clean_num,
                        context: cleaned.chars().take(90).collect(),
                    });
                }
            }
        } else {
            i += 1;
        }
    }

    claims
}

fn is_claim_backed(claim: &MetricClaim, evidence_norm: &str, evidence_compact: &str) -> bool {
    if evidence_norm.is_empty() {
        return false;
    }
    let metric_compact = normalize_for_lookup(&claim.metric).replace(' ', "");
    if evidence_compact.contains(&metric_compact) {
        return true;
    }
    // Also check exact number token boundaries inside normalized evidence text
    let needle = &claim.number_key;
    for (idx, _) in evidence_norm.match_indices(needle) {
        let before_digit = idx > 0
            && evidence_norm[..idx]
                .chars()
                .next_back()
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false);
        let after_idx = idx + needle.len();
        let after_digit = evidence_norm[after_idx..]
            .chars()
            .next()
            .map(|c| c.is_ascii_digit())
            .unwrap_or(false);
        if !before_digit && !after_digit {
            return true;
        }
    }
    false
}

fn contains_placeholder_marker(lower_line: &str, marker: &str) -> bool {
    if !marker.chars().all(|c| c.is_ascii_alphabetic()) {
        return lower_line.contains(marker);
    }
    for (idx, _) in lower_line.match_indices(marker) {
        let before_alnum = idx > 0
            && lower_line[..idx]
                .chars()
                .next_back()
                .map(|c| c.is_ascii_alphanumeric())
                .unwrap_or(false);
        let after_idx = idx + marker.len();
        let after_alnum = lower_line[after_idx..]
            .chars()
            .next()
            .map(|c| c.is_ascii_alphanumeric())
            .unwrap_or(false);
        if !before_alnum && !after_alnum {
            return true;
        }
    }
    false
}

/// Cross-check quantitative claims and unconfirmed placeholders in `resume_markdown`
/// against the local STAR/XYZ ledger `evidence_markdown`.
pub fn audit_evidence_claims(resume_markdown: &str, evidence_markdown: &str) -> EvidenceAuditReport {
    let evidence_norm = normalize_for_lookup(evidence_markdown);
    let evidence_compact: String = evidence_norm
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let evidence_provided = !evidence_compact.is_empty();

    let mut all_claims = Vec::new();
    let mut placeholders = Vec::new();

    for (idx, raw_line) in resume_markdown.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("![avatar:") {
            continue;
        }
        let cleaned = strip_non_prose_markup(trimmed);
        let lower = cleaned.to_ascii_lowercase();

        for marker in PLACEHOLDER_MARKERS {
            if contains_placeholder_marker(&lower, marker) {
                placeholders.push(PlaceholderHit {
                    line: line_no,
                    marker: (*marker).to_string(),
                    context: cleaned.chars().take(90).collect(),
                });
                break;
            }
        }

        // Only inspect bullets / body lines for quantitative claims (skip contact lines above first section)
        all_claims.extend(extract_line_metrics(line_no, &cleaned));
    }

    let mut backed_list = Vec::new();
    let mut unbacked_claims = Vec::new();
    for claim in all_claims {
        if is_claim_backed(&claim, &evidence_norm, &evidence_compact) {
            backed_list.push(claim);
        } else {
            unbacked_claims.push(claim);
        }
    }

    let total_claims = backed_list.len() + unbacked_claims.len();
    let backed_claims = backed_list.len();
    let coverage_ratio = if total_claims == 0 {
        1.0
    } else {
        (backed_claims as f64 / total_claims as f64 * 1000.0).round() / 1000.0
    };

    EvidenceAuditReport {
        evidence_provided,
        total_claims,
        backed_claims,
        coverage_ratio,
        backed_list,
        unbacked_claims,
        placeholders,
    }
}
