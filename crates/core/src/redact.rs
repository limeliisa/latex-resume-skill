//! Pure-Rust offline resume privacy redactor.
//!
//! Strips or masks personally identifiable information (emails, phone numbers,
//! avatar lines, candidate header name, and user-specified sensitive terms) so
//! candidates can safely share resumes for peer review, mentoring, or critique
//! without leaking contact details or confidential company names.
//!
//! Note: `RedactionReport` intentionally omits original matched values so JSON
//! logs and diagnostics never echo redacted PII.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RedactionOptions {
    pub mask_name: bool,
    pub mask_avatar: bool,
    pub mask_emails: bool,
    pub mask_phones: bool,
    pub custom_terms: Vec<String>,
}

impl Default for RedactionOptions {
    fn default() -> Self {
        Self {
            mask_name: false,
            mask_avatar: true,
            mask_emails: true,
            mask_phones: true,
            custom_terms: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactionReport {
    pub redacted_markdown: String,
    pub name_redacted: bool,
    pub avatar_removed: bool,
    pub emails_redacted: usize,
    pub phones_redacted: usize,
    pub custom_redactions: usize,
    pub total_redactions: usize,
}

fn is_avatar_line(trimmed: &str) -> bool {
    (trimmed.starts_with("![avatar:") && trimmed.ends_with(']'))
        || (trimmed.starts_with("![avatar](") && trimmed.ends_with(')'))
}

fn is_email_local_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn is_email_domain_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
}

fn redact_emails_in_line(line: &str) -> (String, usize) {
    // First strip `mailto:user@domain` markdown link targets cleanly into `[EMAIL]`
    let mut working = String::with_capacity(line.len());
    let mut count = 0usize;
    let bytes = line.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        // Check Markdown `[label](mailto:...)`
        if bytes[i] == b'['
            && let Some(mid) = line[i + 1..].find("](mailto:")
        {
            let url_start = i + 1 + mid + 2;
            if let Some(close) = line[url_start..].find(')') {
                working.push_str("REDACTED_EMAIL");
                count += 1;
                i = url_start + close + 1;
                continue;
            }
        }

        // Check bare `mailto:addr` (byte-level check so multi-byte UTF-8 never panics)
        if bytes.len() >= i + 7 && bytes[i..i + 7].eq_ignore_ascii_case(b"mailto:") {
            let mut end = i + 7;
            while end < bytes.len()
                && !bytes[end].is_ascii_whitespace()
                && !matches!(bytes[end], b')' | b']' | b'>' | b',' | b';')
            {
                end += 1;
            }
            if bytes[i + 7..end].contains(&b'@') {
                working.push_str("REDACTED_EMAIL");
                count += 1;
                i = end;
                continue;
            }
        }

        // Check bare `local@domain.tld`
        if bytes[i] == b'@' && i > 0 {
            // Find local part start inside `working`? Easier: match forward from start of token!
            working.push('@');
            i += 1;
            continue;
        }

        // Lookahead from a valid email local-part start
        if is_email_local_char(bytes[i])
            && (i == 0 || !is_email_local_char(bytes[i - 1]))
            && let Some((end, ok)) = match_bare_email(bytes, i)
            && ok
        {
            working.push_str("REDACTED_EMAIL");
            count += 1;
            i = end;
            continue;
        }

        let ch = line[i..].chars().next().unwrap();
        working.push(ch);
        i += ch.len_utf8();
    }

    (working, count)
}

fn match_bare_email(bytes: &[u8], start: usize) -> Option<(usize, bool)> {
    let mut j = start;
    while j < bytes.len() && is_email_local_char(bytes[j]) {
        j += 1;
    }
    if j == start || j >= bytes.len() || bytes[j] != b'@' {
        return None;
    }
    let dom_start = j + 1;
    let mut k = dom_start;
    while k < bytes.len() && is_email_domain_char(bytes[k]) {
        k += 1;
    }
    // Trim trailing punctuation dots/hyphens
    while k > dom_start && matches!(bytes[k - 1], b'.' | b'-') {
        k -= 1;
    }
    let domain = std::str::from_utf8(&bytes[dom_start..k]).ok()?;
    let dot = domain.rfind('.')?;
    let tld = &domain[dot + 1..];
    let valid = dot >= 1 && tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic());
    Some((k, valid))
}

fn is_phone_boundary_before(line: &str, idx: usize) -> bool {
    if idx == 0 {
        return true;
    }
    let prev = line[..idx].chars().next_back().unwrap();
    !prev.is_ascii_alphanumeric() && prev != '.'
}

fn is_phone_boundary_after(line: &str, idx: usize) -> bool {
    if idx >= line.len() {
        return true;
    }
    let next = line[idx..].chars().next().unwrap();
    !next.is_ascii_alphanumeric()
}

fn match_phone_at(line: &str, start: usize) -> Option<usize> {
    if !is_phone_boundary_before(line, start) {
        return None;
    }
    let bytes = line.as_bytes();
    let b0 = bytes[start];
    if !(b0.is_ascii_digit() || b0 == b'+' || b0 == b'(') {
        return None;
    }

    // Consume candidate phone sequence: optional leading +, digits, spaces, '-', '(', ')'
    let mut i = start;
    let mut digits = String::new();
    let mut has_plus = false;
    let mut has_sep = false;

    if bytes[i] == b'+' {
        has_plus = true;
        i += 1;
    }

    let mut last_digit_end = start;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_digit() {
            digits.push(b as char);
            i += 1;
            last_digit_end = i;
        } else if matches!(b, b'-' | b' ' | b'(' | b')') {
            // Avoid consuming double spaces or trailing separators
            if b == b' ' && i + 1 < bytes.len() && bytes[i + 1] == b' ' {
                break;
            }
            if !digits.is_empty() || b == b'(' {
                has_sep = true;
            }
            i += 1;
        } else {
            break;
        }
        if digits.len() > 15 {
            return None;
        }
    }

    if last_digit_end <= start || !is_phone_boundary_after(line, last_digit_end) {
        return None;
    }

    let raw_match = &line[start..last_digit_end];
    // Reject obvious year ranges like `2021 - 2025` (8 digits starting with 19/20 and containing ` - `)
    if raw_match.contains(" - ") && digits.len() == 8 {
        return None;
    }

    let is_cn_mobile = digits.len() == 11
        && digits.starts_with('1')
        && matches!(digits.as_bytes()[1], b'3'..=b'9');
    let is_cn_intl = has_plus
        && digits.len() == 13
        && digits.starts_with("861")
        && matches!(digits.as_bytes()[3], b'3'..=b'9');
    let is_intl_or_us =
        (has_plus && (10..=15).contains(&digits.len())) || (has_sep && digits.len() == 10);

    if is_cn_mobile || is_cn_intl || is_intl_or_us {
        Some(last_digit_end)
    } else {
        None
    }
}

fn redact_phones_in_line(line: &str) -> (String, usize) {
    let mut out = String::with_capacity(line.len());
    let mut count = 0usize;
    let mut i = 0usize;
    while i < line.len() {
        if let Some(end) = match_phone_at(line, i) {
            out.push_str("REDACTED_PHONE");
            count += 1;
            i = end;
            continue;
        }
        let ch = line[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    (out, count)
}

fn redact_custom_term(text: &str, term: &str) -> (String, usize) {
    if term.is_empty() {
        return (text.to_string(), 0);
    }
    // Case-insensitive match for pure ASCII terms, exact match for Unicode/CJK terms
    if term.is_ascii() {
        let lower_text = text.to_ascii_lowercase();
        let lower_term = term.to_ascii_lowercase();
        let mut out = String::with_capacity(text.len());
        let mut count = 0usize;
        let mut cursor = 0usize;
        while let Some(rel) = lower_text[cursor..].find(&lower_term) {
            let abs = cursor + rel;
            out.push_str(&text[cursor..abs]);
            out.push_str("REDACTED");
            count += 1;
            cursor = abs + lower_term.len();
        }
        out.push_str(&text[cursor..]);
        (out, count)
    } else {
        let count = text.matches(term).count();
        if count == 0 {
            (text.to_string(), 0)
        } else {
            (text.replace(term, "REDACTED"), count)
        }
    }
}

/// Deterministically redact PII and custom sensitive terms from resume Markdown.
pub fn redact_resume_markdown(source: &str, options: &RedactionOptions) -> RedactionReport {
    let normalized = source.replace("\r\n", "\n");
    let mut out_lines: Vec<String> = Vec::new();

    let mut name_redacted = false;
    let mut avatar_removed = false;
    let mut emails_redacted = 0usize;
    let mut phones_redacted = 0usize;
    let mut custom_redactions = 0usize;
    let mut extracted_name: Option<String> = None;

    for raw_line in normalized.lines() {
        let trimmed = raw_line.trim();

        if options.mask_avatar && is_avatar_line(trimmed) {
            avatar_removed = true;
            continue;
        }

        if options.mask_name
            && !name_redacted
            && let Some(name_part) = trimmed.strip_prefix("# ")
        {
            let clean_name = name_part.trim();
            if clean_name.chars().count() >= 2 {
                extracted_name = Some(clean_name.to_string());
            }
            out_lines.push("# REDACTED_CANDIDATE".to_string());
            name_redacted = true;
            continue;
        }

        let mut line = raw_line.to_string();
        if options.mask_emails {
            let (next, n) = redact_emails_in_line(&line);
            line = next;
            emails_redacted += n;
        }
        if options.mask_phones {
            let (next, n) = redact_phones_in_line(&line);
            line = next;
            phones_redacted += n;
        }
        out_lines.push(line);
    }

    let mut result = out_lines.join("\n");
    if normalized.ends_with('\n') {
        result.push('\n');
    }

    // Also mask later body occurrences of the candidate's header name if requested
    if let Some(ref candidate_name) = extracted_name {
        let (next, n) = redact_custom_term(&result, candidate_name);
        if n > 0 {
            result = next;
            custom_redactions += n;
        }
    }

    // Apply custom terms longest-first to avoid partial sub-term collisions
    let mut terms: Vec<String> = options
        .custom_terms
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    terms.sort_by_key(|a| std::cmp::Reverse(a.chars().count()));
    terms.dedup();

    for term in &terms {
        let (next, n) = redact_custom_term(&result, term);
        result = next;
        custom_redactions += n;
    }

    let total_redactions = usize::from(name_redacted)
        + usize::from(avatar_removed)
        + emails_redacted
        + phones_redacted
        + custom_redactions;

    RedactionReport {
        redacted_markdown: result,
        name_redacted,
        avatar_removed,
        emails_redacted,
        phones_redacted,
        custom_redactions,
        total_redactions,
    }
}
