//! Pure-Rust offline resume exporters: ATS-friendly plain text and self-contained HTML5.
//!
//! Converts the repository's restricted resume Markdown format into:
//! - Logical reading-order plain text (`txt`) suitable for pasting into ATS portals
//!   (Workday, Greenhouse, Boss Zhipin, etc.) with zero raw markup noise.
//! - Self-contained, print-ready HTML5 (`html`) styled from the selected declarative
//!   `TemplateSpec` with strict XSS escaping, `http/https/mailto` link allowlisting,
//!   and zero external network requests.

use crate::markdown::{is_ascii_punctuation, parse_dimension, split_entry};
use crate::templates::{PaperSize, TemplateSpec};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Txt,
    Html,
}

impl ExportFormat {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "txt" | "text" | "ats" | "plain" => Ok(Self::Txt),
            "html" | "htm" => Ok(Self::Html),
            other => Err(format!(
                "Unsupported export format '{other}'; choose txt or html"
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InlineMode {
    Plain,
    Html,
}

pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn is_safe_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    (lower.starts_with("http://") && trimmed.len() > 7)
        || (lower.starts_with("https://") && trimmed.len() > 8)
        || (lower.starts_with("mailto:") && trimmed.len() > 7)
}

fn render_inline(text: &str, mode: InlineMode, depth: usize) -> String {
    if depth > 16 {
        return match mode {
            InlineMode::Plain => text.to_string(),
            InlineMode::Html => escape_html(text),
        };
    }

    let mut out = String::with_capacity(text.len() + 16);
    let mut i = 0usize;
    while i < text.len() {
        let rest = &text[i..];

        // Escaped ASCII punctuation: `\*` -> `*`
        if let Some(after_bs) = rest.strip_prefix('\\')
            && let Some(next_ch) = after_bs.chars().next()
            && is_ascii_punctuation(next_ch)
        {
            match mode {
                InlineMode::Plain => out.push(next_ch),
                InlineMode::Html => out.push_str(&escape_html(&next_ch.to_string())),
            }
            i += 1 + next_ch.len_utf8();
            continue;
        }

        // Inline vector logo token `![logo:slug]` or `![logo:slug@14]`
        if let Some(after_logo) = rest.strip_prefix("![logo:")
            && let Some(close) = after_logo.find(']')
        {
            i += "![logo:".len() + close + 1;
            continue;
        }

        // Bold `**...**`
        if let Some(after_bold) = rest.strip_prefix("**")
            && let Some(close) = after_bold.find("**")
            && close > 0
        {
            let inner = render_inline(&after_bold[..close], mode, depth + 1);
            match mode {
                InlineMode::Plain => out.push_str(&inner),
                InlineMode::Html => {
                    out.push_str("<strong>");
                    out.push_str(&inner);
                    out.push_str("</strong>");
                }
            }
            i += 2 + close + 2;
            continue;
        }

        // Size span `<size:12>...</size>`
        if let Some(after_size) = rest.strip_prefix("<size:")
            && let Some(gt) = after_size.find('>')
            && let Some(close_tag) = after_size[gt + 1..].find("</size>")
        {
            let raw_size = &after_size[..gt];
            let inner_raw = &after_size[gt + 1..gt + 1 + close_tag];
            let inner = render_inline(inner_raw, mode, depth + 1);
            match mode {
                InlineMode::Plain => out.push_str(&inner),
                InlineMode::Html => {
                    if let Ok(sz) = parse_dimension(raw_size, 8.0, 32.0) {
                        out.push_str(&format!("<span style=\"font-size:{sz}pt\">{inner}</span>"));
                    } else {
                        out.push_str(&inner);
                    }
                }
            }
            i += "<size:".len() + gt + 1 + close_tag + "</size>".len();
            continue;
        }

        // Link `[label](url)` with escape-aware closing `)` scan (supports `\( ... \)`)
        if rest.starts_with('[')
            && let Some(mid) = rest[1..].find("](")
        {
            let label_raw = &rest[1..1 + mid];
            let url_start = 1 + mid + 2;
            if let Some(close_paren) = find_unescaped_close_paren(&rest[url_start..]) {
                let raw_url = &rest[url_start..url_start + close_paren];
                let unescaped_url = unescape_url(raw_url);
                let label = render_inline(label_raw, mode, depth + 1);
                match mode {
                    InlineMode::Plain => {
                        out.push_str(&label);
                        if is_safe_url(&unescaped_url) && !label.contains(&unescaped_url) {
                            let display_url = unescaped_url
                                .strip_prefix("mailto:")
                                .unwrap_or(&unescaped_url);
                            if !label.contains(display_url) {
                                out.push_str(" (");
                                out.push_str(display_url);
                                out.push(')');
                            }
                        }
                    }
                    InlineMode::Html => {
                        if is_safe_url(&unescaped_url) {
                            out.push_str("<a href=\"");
                            out.push_str(&escape_html(&unescaped_url));
                            out.push_str("\" target=\"_blank\" rel=\"noopener noreferrer\">");
                            out.push_str(&label);
                            out.push_str("</a>");
                        } else {
                            out.push_str(&label);
                        }
                    }
                }
                i += url_start + close_paren + 1;
                continue;
            }
        }

        let ch = rest.chars().next().unwrap();
        match mode {
            InlineMode::Plain => out.push(ch),
            InlineMode::Html => out.push_str(&escape_html(&ch.to_string())),
        }
        i += ch.len_utf8();
    }
    out
}

fn find_unescaped_close_paren(slice: &str) -> Option<usize> {
    let mut i = 0usize;
    while i < slice.len() {
        let rest = &slice[i..];
        let ch = rest.chars().next()?;
        if ch == '\\'
            && let Some(next) = rest[1..].chars().next()
            && is_ascii_punctuation(next)
        {
            i += 1 + next.len_utf8();
            continue;
        }
        if ch == ')' {
            return Some(i);
        }
        i += ch.len_utf8();
    }
    None
}

fn sanitize_css_hex<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    let trimmed = value.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or("");
    if (hex.len() == 3 || hex.len() == 6) && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        trimmed
    } else {
        fallback
    }
}

fn detect_html_lang(source: &str) -> &'static str {
    if source
        .chars()
        .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c) || ('\u{3400}'..='\u{4DBF}').contains(&c))
    {
        "zh-CN"
    } else {
        "en"
    }
}

fn unescape_url(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(&next) = chars.peek()
            && is_ascii_punctuation(next)
        {
            out.push(next);
            chars.next();
            continue;
        }
        out.push(c);
    }
    out
}

fn is_avatar_line(trimmed: &str) -> bool {
    (trimmed.starts_with("![avatar:") && trimmed.ends_with(']'))
        || (trimmed.starts_with("![avatar](") && trimmed.ends_with(')'))
}

#[derive(Debug, Clone)]
enum Block {
    Name(String),
    HeaderLine(String),
    Section(String),
    Entry {
        org: String,
        role: String,
        date: String,
    },
    Bullet(String),
    Paragraph(String),
}

fn parse_blocks(source: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut seen_section = false;
    for raw in source.replace("\r\n", "\n").lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || is_avatar_line(trimmed) {
            continue;
        }
        if let Some(name) = trimmed.strip_prefix("# ") {
            blocks.push(Block::Name(name.trim().to_string()));
        } else if let Some(sec) = trimmed.strip_prefix("## ") {
            seen_section = true;
            blocks.push(Block::Section(sec.trim().to_string()));
        } else if let Some(entry) = trimmed.strip_prefix("### ") {
            seen_section = true;
            let parts = split_entry(entry);
            let org = parts.first().map(|s| s.trim().to_string()).unwrap_or_default();
            let role = parts.get(1).map(|s| s.trim().to_string()).unwrap_or_default();
            let date = parts.get(2).map(|s| s.trim().to_string()).unwrap_or_default();
            blocks.push(Block::Entry { org, role, date });
        } else if let Some(bullet) = trimmed.strip_prefix("- ") {
            seen_section = true;
            blocks.push(Block::Bullet(bullet.trim().to_string()));
        } else if !seen_section {
            blocks.push(Block::HeaderLine(trimmed.to_string()));
        } else {
            blocks.push(Block::Paragraph(trimmed.to_string()));
        }
    }
    blocks
}

/// Export resume Markdown into clean, logical reading-order ATS plain text.
pub fn export_ats_text(source: &str) -> String {
    let blocks = parse_blocks(source);
    let mut lines: Vec<String> = Vec::new();

    for block in blocks {
        match block {
            Block::Name(name) => {
                let text = render_inline(&name, InlineMode::Plain, 0);
                let text = text.trim();
                lines.push(text.to_string());
                lines.push("=".repeat(text.chars().count().clamp(8, 48)));
            }
            Block::HeaderLine(line) => {
                let text = render_inline(&line, InlineMode::Plain, 0);
                let clean = collapse_spaces(&text);
                if !clean.is_empty() {
                    lines.push(clean);
                }
            }
            Block::Section(sec) => {
                if !lines.is_empty() {
                    lines.push(String::new());
                }
                let text = collapse_spaces(&render_inline(&sec, InlineMode::Plain, 0));
                lines.push(text.clone());
                lines.push("-".repeat(text.chars().count().clamp(6, 48)));
            }
            Block::Entry { org, role, date } => {
                let o = collapse_spaces(&render_inline(&org, InlineMode::Plain, 0));
                let r = collapse_spaces(&render_inline(&role, InlineMode::Plain, 0));
                let d = collapse_spaces(&render_inline(&date, InlineMode::Plain, 0));
                let mut parts = Vec::new();
                if !o.is_empty() {
                    parts.push(o);
                }
                if !r.is_empty() {
                    parts.push(r);
                }
                let mut heading = parts.join(" | ");
                if !d.is_empty() {
                    if !heading.is_empty() {
                        heading.push_str("  [");
                        heading.push_str(&d);
                        heading.push(']');
                    } else {
                        heading = d;
                    }
                }
                if !heading.is_empty() {
                    lines.push(heading);
                }
            }
            Block::Bullet(item) => {
                let text = collapse_spaces(&render_inline(&item, InlineMode::Plain, 0));
                if !text.is_empty() {
                    lines.push(format!("- {text}"));
                }
            }
            Block::Paragraph(p) => {
                let text = collapse_spaces(&render_inline(&p, InlineMode::Plain, 0));
                if !text.is_empty() {
                    lines.push(text);
                }
            }
        }
    }

    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn collapse_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for ch in s.trim().chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out
}

fn css_font_stack(font_family: &str) -> &'static str {
    let lower = font_family.to_ascii_lowercase();
    if lower.contains("serif") || lower.contains("termes") || lower.contains("times") {
        "\"TeX Gyre Termes\", \"Times New Roman\", Georgia, \"Noto Serif SC\", \"Songti SC\", serif"
    } else {
        "-apple-system, BlinkMacSystemFont, \"Segoe UI\", \"Noto Sans SC\", \"PingFang SC\", \"Microsoft YaHei\", sans-serif"
    }
}

/// Export resume Markdown into a single offline, print-friendly HTML5 document
/// styled with the selected `TemplateSpec` palette, typography, and paper size.
pub fn export_standalone_html(
    source: &str,
    template: &TemplateSpec,
    paper: PaperSize,
) -> String {
    let blocks = parse_blocks(source);
    let title = blocks
        .iter()
        .find_map(|b| match b {
            Block::Name(n) => Some(collapse_spaces(&render_inline(n, InlineMode::Plain, 0))),
            _ => None,
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Resume".to_string());

    let layout = &template.layout;
    let accent = sanitize_css_hex(&layout.colors.stronggray, "#111827");
    let body_color = sanitize_css_hex(&layout.colors.bodygray, "#333333");
    let muted = sanitize_css_hex(&layout.colors.mutedgray, "#666666");
    let link_color = sanitize_css_hex(&layout.colors.linkblue, "#1d4ed8");
    let html_lang = detect_html_lang(source);
    let font_stack = css_font_stack(&layout.font_family);
    let header_align = match layout.header_align.as_str() {
        "left" => "left",
        "right" => "right",
        _ => "center",
    };
    let (page_w, page_css) = match paper {
        PaperSize::A4 => ("210mm", "A4"),
        PaperSize::Letter => ("215.9mm", "letter"),
    };

    let mut body_html = String::new();
    let mut in_list = false;
    let mut header_open = false;

    for block in blocks {
        match block {
            Block::Name(name) => {
                if !header_open {
                    body_html.push_str("<header class=\"resume-header\">\n");
                    header_open = true;
                }
                body_html.push_str("  <h1>");
                body_html.push_str(&render_inline(&name, InlineMode::Html, 0));
                body_html.push_str("</h1>\n");
            }
            Block::HeaderLine(line) => {
                if !header_open {
                    body_html.push_str("<header class=\"resume-header\">\n");
                    header_open = true;
                }
                body_html.push_str("  <p class=\"contact-line\">");
                body_html.push_str(&render_inline(&line, InlineMode::Html, 0));
                body_html.push_str("</p>\n");
            }
            Block::Section(sec) => {
                if in_list {
                    body_html.push_str("</ul>\n");
                    in_list = false;
                }
                if header_open {
                    body_html.push_str("</header>\n");
                    header_open = false;
                }
                body_html.push_str("<h2 class=\"section-heading\">");
                body_html.push_str(&render_inline(&sec, InlineMode::Html, 0));
                body_html.push_str("</h2>\n");
            }
            Block::Entry { org, role, date } => {
                if in_list {
                    body_html.push_str("</ul>\n");
                    in_list = false;
                }
                if header_open {
                    body_html.push_str("</header>\n");
                    header_open = false;
                }
                body_html.push_str("<div class=\"entry\">\n");
                body_html.push_str("  <div class=\"entry-left\">");
                if !org.trim().is_empty() {
                    body_html.push_str("<strong class=\"entry-org\">");
                    body_html.push_str(&render_inline(&org, InlineMode::Html, 0));
                    body_html.push_str("</strong>");
                }
                if !role.trim().is_empty() {
                    if !org.trim().is_empty() {
                        body_html.push_str(" <span class=\"entry-sep\">·</span> ");
                    }
                    body_html.push_str("<span class=\"entry-role\">");
                    body_html.push_str(&render_inline(&role, InlineMode::Html, 0));
                    body_html.push_str("</span>");
                }
                body_html.push_str("</div>\n");
                if !date.trim().is_empty() {
                    body_html.push_str("  <div class=\"entry-date\">");
                    body_html.push_str(&render_inline(&date, InlineMode::Html, 0));
                    body_html.push_str("</div>\n");
                }
                body_html.push_str("</div>\n");
            }
            Block::Bullet(item) => {
                if header_open {
                    body_html.push_str("</header>\n");
                    header_open = false;
                }
                if !in_list {
                    body_html.push_str("<ul class=\"bullets\">\n");
                    in_list = true;
                }
                body_html.push_str("  <li>");
                body_html.push_str(&render_inline(&item, InlineMode::Html, 0));
                body_html.push_str("</li>\n");
            }
            Block::Paragraph(p) => {
                if in_list {
                    body_html.push_str("</ul>\n");
                    in_list = false;
                }
                if header_open {
                    body_html.push_str("</header>\n");
                    header_open = false;
                }
                body_html.push_str("<p class=\"body-para\">");
                body_html.push_str(&render_inline(&p, InlineMode::Html, 0));
                body_html.push_str("</p>\n");
            }
        }
    }

    if in_list {
        body_html.push_str("</ul>\n");
    }
    if header_open {
        body_html.push_str("</header>\n");
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="{html_lang}">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <meta name="generator" content="latex-resume-skill ({tpl_id})">
  <title>{escaped_title}</title>
  <style>
    :root {{
      --accent: {accent};
      --body: {body_color};
      --muted: {muted};
      --link: {link_color};
    }}
    * {{ box-sizing: border-box; }}
    body {{
      margin: 0;
      padding: 24px 12px;
      background: #f3f4f6;
      color: var(--body);
      font-family: {font_stack};
      font-size: 10.5pt;
      line-height: 1.42;
      -webkit-font-smoothing: antialiased;
    }}
    .page {{
      width: min({page_w}, 100%);
      margin: 0 auto;
      background: #ffffff;
      padding: {mt}mm {mr}mm {mb}mm {ml}mm;
      box-shadow: 0 6px 24px rgba(15, 23, 42, 0.08);
      border-radius: 4px;
    }}
    .resume-header {{
      text-align: {header_align};
      margin-bottom: 10pt;
    }}
    .resume-header h1 {{
      margin: 0 0 4pt;
      font-size: {name_size}pt;
      color: var(--accent);
      letter-spacing: 0.01em;
    }}
    .contact-line {{
      margin: 2pt 0;
      color: var(--muted);
      font-size: 9.5pt;
    }}
    .section-heading {{
      margin: 12pt 0 5pt;
      padding-bottom: 2.5pt;
      font-size: {section_size}pt;
      color: var(--accent);
      border-bottom: 1pt solid var(--accent);
    }}
    .entry {{
      display: flex;
      justify-content: space-between;
      align-items: baseline;
      gap: 12pt;
      margin: 6pt 0 2pt;
    }}
    .entry-org {{ color: var(--accent); }}
    .entry-sep {{ color: var(--muted); margin: 0 2pt; }}
    .entry-date {{
      color: var(--muted);
      font-size: 9.5pt;
      white-space: nowrap;
      flex-shrink: 0;
    }}
    .bullets {{
      margin: 2pt 0 5pt;
      padding-left: 15pt;
    }}
    .bullets li {{
      margin: 1.8pt 0;
    }}
    .body-para {{
      margin: 3pt 0;
    }}
    a {{
      color: var(--link);
      text-decoration: none;
    }}
    a:hover {{ text-decoration: underline; }}
    @page {{
      size: {page_css};
      margin: 0;
    }}
    @media print {{
      body {{
        background: #ffffff;
        padding: 0;
      }}
      .page {{
        width: 100%;
        box-shadow: none;
        border-radius: 0;
      }}
    }}
  </style>
</head>
<body>
  <main class="page">
{body_html}  </main>
</body>
</html>
"#,
        tpl_id = escape_html(&template.id),
        escaped_title = escape_html(&title),
        accent = accent,
        body_color = body_color,
        muted = muted,
        link_color = link_color,
        font_stack = font_stack,
        page_w = page_w,
        mt = layout.margins.top,
        mr = layout.margins.right,
        mb = layout.margins.bottom,
        ml = layout.margins.left,
        header_align = header_align,
        name_size = layout.name_size,
        section_size = layout.section_size,
        page_css = page_css,
        body_html = body_html
    )
}
