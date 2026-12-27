//! Pure-Rust importer for migrating existing Markdown resumes, legacy `private/<name>/`
//! workspaces, or text-based PDF resumes directly into the file-first local Resume Library.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::library::{
    CreateResumeRequest, ResumeDetail, SaveResumeRequest, UpdateDocMetaRequest, create_resume,
    ensure_library, import_doc_file, save_resume_content, set_resume_avatar, update_doc_meta,
};
use crate::markdown::validate_font_size;
use crate::templates::{PaperSize, get_template};
use crate::verify::extract_pdf_lines;

const SECTION_HEADINGS: &[&str] = &[
    "工作经历",
    "实习经历",
    "项目经历",
    "项目经验",
    "教育背景",
    "教育经历",
    "专业技能",
    "技能特长",
    "个人技能",
    "科研经历",
    "学术成果",
    "发表论文",
    "获奖荣誉",
    "个人总结",
    "自我评价",
    "开源贡献",
    "experience",
    "work experience",
    "professional experience",
    "education",
    "projects",
    "selected projects",
    "skills",
    "technical skills",
    "publications",
    "awards",
    "honors",
    "summary",
    "leadership",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResumeRequest {
    pub source_path: PathBuf,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub target_role: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub template_id: Option<String>,
    #[serde(default)]
    pub paper: Option<String>,
    #[serde(default = "default_true")]
    pub archive_original: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResumeResult {
    pub resume: ResumeDetail,
    pub source_kind: String,
    pub archived_doc_id: Option<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
struct LegacyEditorSettings {
    template: Option<String>,
    paper: Option<String>,
    font_size: Option<f64>,
    pages: Option<usize>,
}

fn detect_lang(text: &str) -> &'static str {
    let cjk = text
        .chars()
        .filter(|c| matches!(*c as u32, 0x4E00..=0x9FFF))
        .count();
    if cjk >= 12 { "zh" } else { "en" }
}

fn extract_h1_title(markdown: &str) -> Option<String> {
    for line in markdown.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("# ") {
            let cleaned = rest.replace("**", "").trim().to_string();
            if !cleaned.is_empty() {
                return Some(cleaned.chars().take(80).collect());
            }
        }
    }
    None
}

fn find_avatar_ref(markdown: &str) -> Option<String> {
    for line in markdown.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("![avatar:")
            && let Some(end) = rest.find(']')
        {
            let target = rest[..end].trim();
            if !target.is_empty() {
                return Some(target.to_string());
            }
        }
    }
    None
}

fn replace_avatar_ref(markdown: &str, new_name: &str) -> String {
    let mut lines = Vec::new();
    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("![avatar:") && trimmed.ends_with(']') {
            lines.push(format!("![avatar:{new_name}]"));
        } else {
            lines.push(line.to_string());
        }
    }
    let mut out = lines.join("\n");
    if markdown.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn is_known_section_heading(line: &str) -> bool {
    let clean = line
        .trim()
        .trim_matches(|c: char| matches!(c, ':' | '：' | '—' | '-' | '·' | '|' | ' '))
        .to_ascii_lowercase();
    SECTION_HEADINGS.contains(&clean.as_str())
}

fn normalize_plain_text_to_markdown(lines: &[String], fallback_title: &str) -> String {
    let mut out = Vec::new();
    let mut non_empty: Vec<&str> = lines
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    if non_empty.is_empty() {
        return format!(
            "# {fallback_title}\n联系信息 · email@example.com\n## 工作经历\n- 请补充可核验的核心经历。\n"
        );
    }

    let first = non_empty.remove(0);
    out.push(format!("# {}", first.trim_start_matches('#').trim()));

    let mut seen_section = false;
    for raw in non_empty {
        if is_known_section_heading(raw) {
            seen_section = true;
            out.push(format!(
                "## {}",
                raw.trim_matches(|c: char| matches!(c, ':' | '：' | ' '))
            ));
            continue;
        }
        let bullet_stripped = raw
            .strip_prefix("• ")
            .or_else(|| raw.strip_prefix("● "))
            .or_else(|| raw.strip_prefix("▪ "))
            .or_else(|| raw.strip_prefix("· "))
            .or_else(|| raw.strip_prefix("- "))
            .or_else(|| raw.strip_prefix("•"))
            .or_else(|| raw.strip_prefix("●"));

        if let Some(body) = bullet_stripped {
            if !seen_section {
                seen_section = true;
                out.push("## 核心经历".to_string());
            }
            let b = body.trim();
            if !b.is_empty() {
                out.push(format!("- {b}"));
            }
        } else {
            out.push(raw.to_string());
        }
    }

    if !seen_section {
        // Ensure at least one section heading so the imported scaffold is valid for the template engine
        out.insert(1.min(out.len()), "## 导入正文（待整理章节结构）".to_string());
    }

    let mut joined = out.join("\n");
    joined.push('\n');
    joined
}

fn resolve_contained_avatar(base_dir: &Path, av_ref: &str) -> Result<Option<PathBuf>, String> {
    let rel = Path::new(av_ref);
    if rel.is_absolute() {
        return Err(format!("已拦截绝对路径头像引用（仅允许相对目录内文件）：{av_ref}"));
    }
    let candidate = base_dir.join(rel);
    if !candidate.exists() {
        return Ok(None);
    }
    let canon_base = base_dir
        .canonicalize()
        .map_err(|e| format!("Failed resolving import directory: {e}"))?;
    let canon_cand = candidate
        .canonicalize()
        .map_err(|e| format!("Failed resolving avatar path: {e}"))?;
    if !canon_cand.starts_with(&canon_base) {
        return Err(format!("已拦截越界头像路径引用：{av_ref}"));
    }
    if canon_cand.is_file() {
        Ok(Some(canon_cand))
    } else {
        Ok(None)
    }
}

/// Import an existing Markdown file, legacy `private/<name>/` workspace directory,
/// or text-based PDF resume directly into the local Resume Library.
pub fn import_resume_into_library(
    library_root: &Path,
    skill_dir: &Path,
    req: ImportResumeRequest,
) -> Result<ImportResumeResult, String> {
    ensure_library(library_root, skill_dir)?;
    let src = &req.source_path;
    if !src.exists() {
        return Err(format!("Import source not found: {}", src.display()));
    }

    let mut warnings = Vec::new();
    let mut archived_doc_id = None;
    let source_kind: String;
    let mut evidence_opt: Option<String> = None;
    let mut jd_opt: Option<String> = None;
    let mut avatar_source: Option<PathBuf> = None;
    let mut template_id = req.template_id.clone().unwrap_or_else(|| "classic".to_string());
    let mut paper = req.paper.clone().unwrap_or_else(|| "a4".to_string());
    let mut font_size = 10.5;
    let mut pages = 1usize;
    let raw_markdown: String;
    let inferred_title: Option<String>;

    if src.is_dir() {
        source_kind = "legacy-workspace".to_string();
        let resume_md = src.join("resume.md");
        if !resume_md.is_file() {
            return Err(format!(
                "Directory {} does not contain resume.md",
                src.display()
            ));
        }
        raw_markdown = fs::read_to_string(&resume_md)
            .map_err(|e| format!("Failed reading {}: {e}", resume_md.display()))?
            .replace("\r\n", "\n");

        if let Ok(ev) = fs::read_to_string(src.join("evidence.md")) {
            evidence_opt = Some(ev.replace("\r\n", "\n"));
        }
        if let Ok(jd) = fs::read_to_string(src.join("jd.md")) {
            jd_opt = Some(jd.replace("\r\n", "\n"));
        }
        if let Ok(settings_raw) = fs::read_to_string(src.join("editor-settings.json"))
            && let Ok(parsed) = serde_json::from_str::<LegacyEditorSettings>(&settings_raw)
        {
            if req.template_id.is_none()
                && let Some(t) = parsed.template
            {
                if get_template(skill_dir, &t).is_ok() {
                    template_id = t;
                } else {
                    warnings.push(format!("旧工作区模板 '{t}' 不存在，已回退为默认 classic 模板。"));
                }
            }
            if req.paper.is_none()
                && let Some(p) = parsed.paper
            {
                if PaperSize::parse(&p).is_ok() {
                    paper = p;
                } else {
                    warnings.push(format!("旧工作区纸张设置 '{p}' 无效，已回退为 a4。"));
                }
            }
            if let Some(fsz) = parsed.font_size {
                if validate_font_size(fsz).is_ok() {
                    font_size = fsz;
                } else {
                    warnings.push(format!("旧工作区字号 {fsz} 超出范围，已回退为 10.5pt。"));
                }
            }
            if let Some(pg) = parsed.pages {
                pages = pg.clamp(1, 20);
            }
        }
        if let Some(av_ref) = find_avatar_ref(&raw_markdown) {
            match resolve_contained_avatar(src, &av_ref) {
                Ok(Some(found)) => avatar_source = Some(found),
                Ok(None) => warnings.push(format!("未在旧工作区找到引用头像文件：{av_ref}")),
                Err(msg) => warnings.push(msg),
            }
        }
        inferred_title = extract_h1_title(&raw_markdown).or_else(|| {
            src.file_name()
                .map(|s| s.to_string_lossy().to_string())
        });
    } else {
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let stem = src
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "imported-resume".to_string());

        match ext.as_str() {
            "md" | "markdown" => {
                source_kind = "markdown".to_string();
                raw_markdown = fs::read_to_string(src)
                    .map_err(|e| format!("Failed reading {}: {e}", src.display()))?
                    .replace("\r\n", "\n");
                if let Some(av_ref) = find_avatar_ref(&raw_markdown)
                    && let Some(parent) = src.parent()
                {
                    match resolve_contained_avatar(parent, &av_ref) {
                        Ok(Some(found)) => avatar_source = Some(found),
                        Ok(None) => {}
                        Err(msg) => warnings.push(msg),
                    }
                }
                inferred_title = extract_h1_title(&raw_markdown).or(Some(stem));
            }
            "txt" => {
                source_kind = "text".to_string();
                let txt = fs::read_to_string(src)
                    .map_err(|e| format!("Failed reading {}: {e}", src.display()))?
                    .replace("\r\n", "\n");
                let lines: Vec<String> = txt.lines().map(|l| l.to_string()).collect();
                raw_markdown = normalize_plain_text_to_markdown(&lines, &stem);
                inferred_title = extract_h1_title(&raw_markdown).or(Some(stem));
                warnings.push("已将纯文本转换为 Markdown 初稿，请核对章节标题（##）与经历条目（### 机构 | 职位 | 日期）。".to_string());
            }
            "pdf" => {
                source_kind = "pdf".to_string();
                let (page_count, lines) = extract_pdf_lines(src)?;
                if lines.is_empty() {
                    return Err(
                        "该 PDF 未提取到可选中文本（可能为纯扫描图片），请使用图片复刻工作流转录后再编辑。"
                            .to_string(),
                    );
                }
                pages = page_count.clamp(1, 20);
                raw_markdown = normalize_plain_text_to_markdown(&lines, &stem);
                inferred_title = extract_h1_title(&raw_markdown).or(Some(stem));
                warnings.push(format!(
                    "已通过纯 Rust Hayro 从 {page_count} 页 PDF 提取 {} 行文本生成可编辑初稿，请核对条目分隔（### 机构 | 职位 | 日期）与排版细节。",
                    lines.len()
                ));
            }
            _ => {
                return Err(format!(
                    "Unsupported import source '.{ext}'. Choose a legacy workspace directory or a .md / .txt / .pdf file."
                ));
            }
        }
    }

    let title = req
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or(inferred_title)
        .unwrap_or_else(|| "导入简历".to_string());

    let lang = detect_lang(&raw_markdown).to_string();

    let mut detail = create_resume(
        library_root,
        skill_dir,
        CreateResumeRequest {
            title,
            id: None,
            target_role: req.target_role,
            company: req.company,
            tags: req.tags,
            lang,
            template_id,
            paper,
            font_size,
            pages,
            initial_source: Some(raw_markdown.clone()),
            initial_jd: jd_opt.clone(),
        },
    )?;

    // Persist imported evidence ledger if present
    if evidence_opt.is_some() {
        let (updated_meta, _) = save_resume_content(
            library_root,
            &detail.meta.id,
            SaveResumeRequest {
                source: detail.source.clone(),
                evidence: evidence_opt.clone(),
                jd: jd_opt,
                auto_snapshot: false,
                snapshot_label: None,
            },
        )?;
        detail.meta = updated_meta;
        if let Some(ev) = evidence_opt {
            detail.evidence = ev;
        }
    }

    // Copy relative avatar into the new library resume and normalize its reference
    if let Some(av_path) = avatar_source {
        match set_resume_avatar(library_root, &detail.meta.id, &av_path) {
            Ok(meta_with_av) => {
                if let Some(ref av_name) = meta_with_av.avatar {
                    let fixed_source = replace_avatar_ref(&detail.source, av_name);
                    if fixed_source != detail.source {
                        let _ = save_resume_content(
                            library_root,
                            &detail.meta.id,
                            SaveResumeRequest {
                                source: fixed_source.clone(),
                                evidence: None,
                                jd: None,
                                auto_snapshot: false,
                                snapshot_label: None,
                            },
                        );
                        detail.source = fixed_source;
                    }
                }
                detail.meta = meta_with_av;
            }
            Err(e) => warnings.push(format!("头像迁移失败（不影响正文导入）：{e}")),
        }
    }

    // Archive original PDF/file in Personal Docs Hub and link it to the imported resume
    if req.archive_original && source_kind == "pdf" {
        match import_doc_file(
            library_root,
            src,
            Some(&format!("原始导入 PDF · {}", detail.meta.title)),
            "original-resume",
            &format!("自动归档自导入简历 {}", detail.meta.id),
            &["imported".to_string()],
        ) {
            Ok(doc) => {
                let _ = update_doc_meta(
                    library_root,
                    &doc.id,
                    UpdateDocMetaRequest {
                        linked_resume_ids: Some(vec![detail.meta.id.clone()]),
                        ..Default::default()
                    },
                );
                archived_doc_id = Some(doc.id);
            }
            Err(e) => warnings.push(format!("原始 PDF 归档至资料中心失败：{e}")),
        }
    }

    Ok(ImportResumeResult {
        resume: detail,
        source_kind,
        archived_doc_id,
        warnings,
    })
}
