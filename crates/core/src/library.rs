use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use similar::{ChangeTag, TextDiff};

use crate::build::{
    BuildOptions, BuildOutcome, DEFAULT_BUILD_TIMEOUT_SECS, DEFAULT_PREVIEW_DPI,
    DEFAULT_TECTONIC_BUNDLE, EngineChoice, build_resume,
};
use crate::evidence::audit_evidence_claims;
use crate::logos::{known_logo_ids, sha256_hex, validate_svg};
use crate::markdown::{lint_markdown, validate_font_size};
use crate::templates::{PaperSize, get_template};
use crate::verify::{VerificationReport, render_pdf_to_pngs, validate_avatar_asset};

pub const MAX_SOURCE_BYTES: usize = 200_000;
pub const MAX_DOC_BYTES: usize = 25 * 1024 * 1024;
const MAX_AUTO_SNAPSHOTS: usize = 40;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryConfig {
    pub schema_version: u32,
    pub active_resume_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeMeta {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub target_role: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_lang")]
    pub lang: String,
    #[serde(default = "default_template")]
    pub template_id: String,
    #[serde(default = "default_paper")]
    pub paper: String,
    #[serde(default = "default_font_size")]
    pub font_size: f64,
    #[serde(default = "default_pages")]
    pub pages: usize,
    #[serde(default)]
    pub avatar: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub snapshot_count: usize,
    #[serde(default)]
    pub last_build_passed: Option<bool>,
    #[serde(default)]
    pub last_build_at: Option<String>,
}

fn default_lang() -> String {
    "zh".to_string()
}
fn default_template() -> String {
    "classic".to_string()
}
fn default_paper() -> String {
    "a4".to_string()
}
fn default_font_size() -> f64 {
    10.5
}
fn default_pages() -> usize {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotMeta {
    pub id: String,
    pub created_at: String,
    pub label: String,
    pub trigger: String, // "manual" | "auto" | "pre_restore" | "init"
    pub template_id: String,
    pub paper: String,
    pub font_size: f64,
    pub pages: usize,
    pub content_sha256: String,
    pub char_count: usize,
    pub line_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeDetail {
    pub meta: ResumeMeta,
    pub source: String,
    pub evidence: String,
    pub jd: String,
    pub snapshots: Vec<SnapshotMeta>,
    pub latest_verification: Option<VerificationReport>,
    pub preview_files: Vec<String>,
    pub pdf_path: Option<String>,
    pub tex_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateResumeRequest {
    pub title: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub target_role: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_lang")]
    pub lang: String,
    #[serde(default = "default_template")]
    pub template_id: String,
    #[serde(default = "default_paper")]
    pub paper: String,
    #[serde(default = "default_font_size")]
    pub font_size: f64,
    #[serde(default = "default_pages")]
    pub pages: usize,
    #[serde(default)]
    pub initial_source: Option<String>,
    #[serde(default)]
    pub initial_jd: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateResumeMetaRequest {
    pub title: Option<String>,
    pub target_role: Option<String>,
    pub company: Option<String>,
    pub tags: Option<Vec<String>>,
    pub template_id: Option<String>,
    pub paper: Option<String>,
    pub font_size: Option<f64>,
    pub pages: Option<usize>,
    pub avatar: Option<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveResumeRequest {
    pub source: String,
    #[serde(default)]
    pub evidence: Option<String>,
    #[serde(default)]
    pub jd: Option<String>,
    #[serde(default)]
    pub auto_snapshot: bool,
    #[serde(default)]
    pub snapshot_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TailorResumeRequest {
    pub source_id: String,
    pub title: String,
    #[serde(default)]
    pub target_role: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub jd: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffLine {
    pub kind: String, // "equal" | "insert" | "delete"
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffResult {
    pub from_ref: String,
    pub to_ref: String,
    pub from_label: String,
    pub to_label: String,
    pub insertions: usize,
    pub deletions: usize,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryDoc {
    pub id: String,
    pub title: String,
    pub category: String, // "original-resume" | "work-doc" | "jd" | "asset" | "other"
    pub filename: String,
    pub original_name: String,
    pub kind: String, // "pdf" | "markdown" | "text" | "image" | "svg"
    pub bytes: u64,
    pub sha256: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub linked_resume_ids: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateDocMetaRequest {
    pub title: Option<String>,
    pub category: Option<String>,
    pub tags: Option<Vec<String>>,
    pub notes: Option<String>,
    pub linked_resume_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocPreview {
    pub doc: LibraryDoc,
    pub file_path: String,
    pub text_content: Option<String>,
    pub preview_images: Vec<String>,
    pub page_count: Option<usize>,
}

pub fn now_iso8601_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format_unix_utc(secs)
}

fn now_millis_stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn format_unix_utc(secs: u64) -> String {
    // Civil date from Unix timestamp (Howard Hinnant's Euclidean affine algorithm)
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

pub fn validate_slug(raw: &str) -> Result<String, String> {
    let slug = raw.trim().to_ascii_lowercase();
    if slug.is_empty() || slug.len() > 48 {
        return Err("Identifier must be 1–48 characters".to_string());
    }
    let bytes = slug.as_bytes();
    if !bytes[0].is_ascii_alphanumeric() {
        return Err("Identifier must start with an ASCII letter or digit".to_string());
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
    {
        return Err("Identifier may only contain [a-z0-9_-]".to_string());
    }
    Ok(slug)
}

fn derive_slug(title: &str, prefix: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 28 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    let suffix = format!("{:x}", now_millis_stamp() & 0xfffff);
    if trimmed.is_empty() {
        format!("{prefix}-{suffix}")
    } else {
        format!("{trimmed}-{suffix}")
    }
}

fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating directory {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension(format!(
        "{}.tmp.{}",
        path.extension().and_then(|e| e.to_str()).unwrap_or("dat"),
        std::process::id()
    ));
    fs::write(&tmp, bytes).map_err(|e| format!("Failed writing temp file: {e}"))?;
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Failed committing file {}: {e}", path.display())
        })?;
    }
    Ok(())
}

fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|e| format!("JSON serialization error: {e}"))?;
    atomic_write_bytes(path, format!("{text}\n").as_bytes())
}

fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for t in tags {
        let cleaned = t.trim().to_string();
        if !cleaned.is_empty() && cleaned.len() <= 32 && seen.insert(cleaned.to_ascii_lowercase()) {
            out.push(cleaned);
        }
    }
    out
}

fn validate_pages(pages: usize) -> Result<usize, String> {
    if !(1..=20).contains(&pages) {
        return Err("Expected page count must be 1–20".to_string());
    }
    Ok(pages)
}

fn validate_category(category: &str) -> Result<String, String> {
    let cat = category.trim().to_ascii_lowercase();
    match cat.as_str() {
        "original-resume" | "work-doc" | "jd" | "asset" | "other" => Ok(cat),
        _ => Err(format!(
            "Unsupported doc category '{category}'; expected original-resume, work-doc, jd, asset, or other"
        )),
    }
}

fn resume_dir(library_root: &Path, id: &str) -> Result<PathBuf, String> {
    let slug = validate_slug(id)?;
    Ok(library_root.join("resumes").join(slug))
}

fn docs_index_path(library_root: &Path) -> PathBuf {
    library_root.join("docs/index.json")
}

fn default_evidence_scaffold(title: &str, role: &str) -> String {
    format!(
        "# Evidence & STAR/XYZ Ledger — {title}\n\n\
         > 仅保存在本地简历库目录，记录真实项目背景、量化前提与待核对问题，避免在正文编造数据。\n\n\
         ## 目标岗位要点\n\n\
         - **目标岗位**：{role}\n\
         - **核心技能匹配**：\n\
         - **量化口径与约束**：\n\n\
         ## 经历证据台账\n\n\
         | 简历条目 | 真实依据（PR/指标/复盘） | 统计条件与基线 | 待确认问题 |\n\
         | --- | --- | --- | --- |\n\
         | （示例）性能优化 | 压测记录 / 监控截图 | QPS、机器规格与对比基线 | 个人贡献与团队边界 |\n"
    )
}

fn default_jd_scaffold(role: &str, company: &str) -> String {
    format!(
        "# 目标岗位 JD — {role}{}\n\n\
         在此粘贴目标岗位的职位描述（JD），便于逐条核对关键词覆盖、项目匹配度与差距问题。\n",
        if company.trim().is_empty() {
            String::new()
        } else {
            format!(" @ {company}")
        }
    )
}

pub fn ensure_library(library_root: &Path, skill_dir: &Path) -> Result<LibraryConfig, String> {
    fs::create_dir_all(library_root.join("resumes"))
        .map_err(|e| format!("Failed creating library resumes dir: {e}"))?;
    fs::create_dir_all(library_root.join("docs/files"))
        .map_err(|e| format!("Failed creating library docs/files dir: {e}"))?;
    fs::create_dir_all(library_root.join("docs/previews"))
        .map_err(|e| format!("Failed creating library docs/previews dir: {e}"))?;

    let index_path = docs_index_path(library_root);
    if !index_path.is_file() {
        atomic_write_json(&index_path, &Vec::<LibraryDoc>::new())?;
    }

    let cfg_path = library_root.join("library.json");
    let mut cfg = if cfg_path.is_file() {
        let raw = fs::read_to_string(&cfg_path)
            .map_err(|e| format!("Failed reading library.json: {e}"))?;
        serde_json::from_str::<LibraryConfig>(&raw).unwrap_or(LibraryConfig {
            schema_version: 1,
            active_resume_id: None,
            updated_at: now_iso8601_utc(),
        })
    } else {
        LibraryConfig {
            schema_version: 1,
            active_resume_id: None,
            updated_at: now_iso8601_utc(),
        }
    };

    let existing = list_resumes(library_root)?;
    if existing.is_empty() {
        let created = create_resume(
            library_root,
            skill_dir,
            CreateResumeRequest {
                title: "中文示例简历（虚构）".to_string(),
                id: Some("starter-zh".to_string()),
                target_role: "软件工程师".to_string(),
                company: String::new(),
                tags: vec!["示例".to_string(), "通用".to_string()],
                lang: "zh".to_string(),
                template_id: "classic".to_string(),
                paper: "a4".to_string(),
                font_size: 10.5,
                pages: 1,
                initial_source: None,
                initial_jd: None,
            },
        )?;
        cfg.active_resume_id = Some(created.meta.id);
        cfg.updated_at = now_iso8601_utc();
        atomic_write_json(&cfg_path, &cfg)?;
    } else if cfg.active_resume_id.is_none() || !cfg_path.is_file() {
        cfg.active_resume_id = existing.first().map(|r| r.id.clone());
        cfg.updated_at = now_iso8601_utc();
        atomic_write_json(&cfg_path, &cfg)?;
    }

    Ok(cfg)
}

pub fn set_active_resume(library_root: &Path, id: &str) -> Result<LibraryConfig, String> {
    let dir = resume_dir(library_root, id)?;
    if !dir.join("meta.json").is_file() {
        return Err(format!("Resume '{id}' does not exist"));
    }
    let cfg = LibraryConfig {
        schema_version: 1,
        active_resume_id: Some(validate_slug(id)?),
        updated_at: now_iso8601_utc(),
    };
    atomic_write_json(&library_root.join("library.json"), &cfg)?;
    Ok(cfg)
}

pub fn list_resumes(library_root: &Path) -> Result<Vec<ResumeMeta>, String> {
    let root = library_root.join("resumes");
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    let entries = fs::read_dir(&root).map_err(|e| format!("Failed reading resumes dir: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let meta_path = path.join("meta.json");
        if !meta_path.is_file() {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&meta_path)
            && let Ok(mut meta) = serde_json::from_str::<ResumeMeta>(&raw)
        {
            meta.snapshot_count = count_snapshots(&path);
            items.push(meta);
        }
    }
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
    Ok(items)
}

fn count_snapshots(resume_path: &Path) -> usize {
    let snaps = resume_path.join("snapshots");
    if !snaps.is_dir() {
        return 0;
    }
    fs::read_dir(snaps)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("json"))
                .count()
        })
        .unwrap_or(0)
}

pub fn create_resume(
    library_root: &Path,
    skill_dir: &Path,
    req: CreateResumeRequest,
) -> Result<ResumeDetail, String> {
    let title = req.title.trim().to_string();
    if title.is_empty() || title.len() > 120 {
        return Err("Resume title must be 1–120 characters".to_string());
    }
    get_template(skill_dir, &req.template_id)?;
    let paper = PaperSize::parse(&req.paper)?;
    validate_font_size(req.font_size)?;
    validate_pages(req.pages)?;

    let slug = match req.id {
        Some(ref explicit) => validate_slug(explicit)?,
        None => validate_slug(&derive_slug(&title, "resume"))?,
    };
    let dir = resume_dir(library_root, &slug)?;
    if dir.exists() {
        return Err(format!("Resume '{slug}' already exists"));
    }

    let source = if let Some(custom) = req.initial_source {
        if custom.len() > MAX_SOURCE_BYTES {
            return Err("Resume source exceeds 200 KB limit".to_string());
        }
        custom.replace("\r\n", "\n")
    } else {
        let example_file = match req.lang.to_ascii_lowercase().as_str() {
            "zh" | "cn" | "zh-cn" => Some("example-zh.md"),
            "en" | "en-us" => Some("example-en.md"),
            "quant-zh" => Some("example-quant-zh.md"),
            "quant" | "quant-en" => Some("example-quant.md"),
            "blank" => None,
            other => {
                return Err(format!(
                    "Unsupported language '{other}'; choose zh, en, quant-zh, quant, or blank"
                ));
            }
        };
        if let Some(fname) = example_file {
            fs::read_to_string(skill_dir.join("assets/templates").join(fname))
                .map_err(|e| format!("Failed reading starter {fname}: {e}"))?
                .replace("\r\n", "\n")
        } else {
            format!("# {title}\n城市 · email@example.com\n## 工作经历\n### 公司名称 | 职位名称 | 2024–2026\n- 填写可核验的核心成果与量化指标。\n")
        }
    };

    fs::create_dir_all(dir.join("snapshots"))
        .map_err(|e| format!("Failed creating snapshots dir: {e}"))?;
    fs::create_dir_all(dir.join("build")).map_err(|e| format!("Failed creating build dir: {e}"))?;

    let now = now_iso8601_utc();
    let meta = ResumeMeta {
        id: slug.clone(),
        title: title.clone(),
        target_role: req.target_role.trim().to_string(),
        company: req.company.trim().to_string(),
        tags: normalize_tags(&req.tags),
        lang: req.lang.to_ascii_lowercase(),
        template_id: req.template_id,
        paper: paper.name().to_string(),
        font_size: req.font_size,
        pages: req.pages,
        avatar: None,
        created_at: now.clone(),
        updated_at: now,
        snapshot_count: 1,
        last_build_passed: None,
        last_build_at: None,
    };

    atomic_write_bytes(&dir.join("resume.md"), source.as_bytes())?;
    let evidence = default_evidence_scaffold(&meta.title, &meta.target_role);
    atomic_write_bytes(&dir.join("evidence.md"), evidence.as_bytes())?;
    let jd = req
        .initial_jd
        .unwrap_or_else(|| default_jd_scaffold(&meta.target_role, &meta.company));
    atomic_write_bytes(&dir.join("jd.md"), jd.as_bytes())?;
    atomic_write_json(&dir.join("meta.json"), &meta)?;

    let _ = create_snapshot(library_root, &slug, "初始版本", "init")?;
    let _ = set_active_resume(library_root, &slug);
    get_resume(library_root, &slug)
}

pub fn duplicate_resume(
    library_root: &Path,
    source_id: &str,
    new_title: Option<&str>,
) -> Result<ResumeDetail, String> {
    let orig = get_resume(library_root, source_id)?;
    let title = new_title
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{} (副本)", orig.meta.title));
    let new_slug = validate_slug(&derive_slug(&title, "resume"))?;
    let new_dir = resume_dir(library_root, &new_slug)?;
    fs::create_dir_all(new_dir.join("snapshots"))
        .map_err(|e| format!("Failed creating snapshots dir: {e}"))?;
    fs::create_dir_all(new_dir.join("build"))
        .map_err(|e| format!("Failed creating build dir: {e}"))?;

    let mut meta = orig.meta.clone();
    let now = now_iso8601_utc();
    meta.id = new_slug.clone();
    meta.title = title;
    meta.created_at = now.clone();
    meta.updated_at = now;
    meta.snapshot_count = 1;
    meta.last_build_passed = None;
    meta.last_build_at = None;

    if let Some(ref av) = orig.meta.avatar {
        let src_av = resume_dir(library_root, source_id)?.join(av);
        if src_av.is_file() {
            fs::copy(&src_av, new_dir.join(av))
                .map_err(|e| format!("Failed copying avatar: {e}"))?;
        } else {
            meta.avatar = None;
        }
    }

    atomic_write_bytes(&new_dir.join("resume.md"), orig.source.as_bytes())?;
    atomic_write_bytes(&new_dir.join("evidence.md"), orig.evidence.as_bytes())?;
    atomic_write_bytes(&new_dir.join("jd.md"), orig.jd.as_bytes())?;
    atomic_write_json(&new_dir.join("meta.json"), &meta)?;

    let _ = create_snapshot(
        library_root,
        &new_slug,
        &format!("复制自 {}", orig.meta.title),
        "init",
    )?;
    let _ = set_active_resume(library_root, &new_slug);
    get_resume(library_root, &new_slug)
}

pub fn get_resume(library_root: &Path, id: &str) -> Result<ResumeDetail, String> {
    let dir = resume_dir(library_root, id)?;
    let meta_path = dir.join("meta.json");
    if !meta_path.is_file() {
        return Err(format!("Resume '{id}' not found"));
    }
    let raw_meta =
        fs::read_to_string(&meta_path).map_err(|e| format!("Failed reading meta.json: {e}"))?;
    let mut meta: ResumeMeta =
        serde_json::from_str(&raw_meta).map_err(|e| format!("Invalid meta.json: {e}"))?;
    let source = fs::read_to_string(dir.join("resume.md")).unwrap_or_default();
    let evidence = fs::read_to_string(dir.join("evidence.md")).unwrap_or_default();
    let jd = fs::read_to_string(dir.join("jd.md")).unwrap_or_default();
    let snapshots = list_snapshots(library_root, id)?;
    meta.snapshot_count = snapshots.len();

    let build_dir = dir.join("build");
    let latest_verification = fs::read_to_string(build_dir.join("verification.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<VerificationReport>(&s).ok());
    let mut preview_files = Vec::new();
    if build_dir.is_dir() {
        let mut numbered: Vec<(usize, PathBuf)> = fs::read_dir(&build_dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let name = p.file_name()?.to_str()?;
                let num = name
                    .strip_prefix("preview-")?
                    .strip_suffix(".png")?
                    .parse::<usize>()
                    .ok()?;
                Some((num, p))
            })
            .collect();
        numbered.sort_by_key(|(n, _)| *n);
        preview_files = numbered
            .into_iter()
            .map(|(_, p)| p.to_string_lossy().to_string())
            .collect();
    }
    let pdf_path = build_dir
        .join("resume.pdf")
        .is_file()
        .then(|| build_dir.join("resume.pdf").to_string_lossy().to_string());
    let tex_path = build_dir
        .join("resume.tex")
        .is_file()
        .then(|| build_dir.join("resume.tex").to_string_lossy().to_string());

    Ok(ResumeDetail {
        meta,
        source,
        evidence,
        jd,
        snapshots,
        latest_verification,
        preview_files,
        pdf_path,
        tex_path,
    })
}

pub fn update_resume_meta(
    library_root: &Path,
    skill_dir: &Path,
    id: &str,
    patch: UpdateResumeMetaRequest,
) -> Result<ResumeMeta, String> {
    let dir = resume_dir(library_root, id)?;
    let meta_path = dir.join("meta.json");
    let raw =
        fs::read_to_string(&meta_path).map_err(|e| format!("Failed reading meta.json: {e}"))?;
    let mut meta: ResumeMeta =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid meta.json: {e}"))?;

    if let Some(title) = patch.title {
        let t = title.trim().to_string();
        if t.is_empty() || t.len() > 120 {
            return Err("Resume title must be 1–120 characters".to_string());
        }
        meta.title = t;
    }
    if let Some(role) = patch.target_role {
        meta.target_role = role.trim().to_string();
    }
    if let Some(company) = patch.company {
        meta.company = company.trim().to_string();
    }
    if let Some(tags) = patch.tags {
        meta.tags = normalize_tags(&tags);
    }
    if let Some(tpl) = patch.template_id {
        get_template(skill_dir, &tpl)?;
        meta.template_id = tpl;
    }
    if let Some(paper) = patch.paper {
        let p = PaperSize::parse(&paper)?;
        meta.paper = p.name().to_string();
    }
    if let Some(fsz) = patch.font_size {
        validate_font_size(fsz)?;
        meta.font_size = fsz;
    }
    if let Some(pg) = patch.pages {
        validate_pages(pg)?;
        meta.pages = pg;
    }
    if let Some(avatar_opt) = patch.avatar {
        meta.avatar = avatar_opt;
    }
    meta.updated_at = now_iso8601_utc();
    meta.snapshot_count = count_snapshots(&dir);
    atomic_write_json(&meta_path, &meta)?;
    Ok(meta)
}

pub fn save_resume_content(
    library_root: &Path,
    id: &str,
    req: SaveResumeRequest,
) -> Result<(ResumeMeta, Option<SnapshotMeta>), String> {
    let normalized = req.source.replace("\r\n", "\n");
    if normalized.len() > MAX_SOURCE_BYTES {
        return Err("Resume source exceeds 200 KB limit".to_string());
    }
    let dir = resume_dir(library_root, id)?;
    let meta_path = dir.join("meta.json");
    if !meta_path.is_file() {
        return Err(format!("Resume '{id}' not found"));
    }

    atomic_write_bytes(&dir.join("resume.md"), normalized.as_bytes())?;
    if let Some(ev) = req.evidence {
        if ev.len() > MAX_SOURCE_BYTES * 2 {
            return Err("Evidence notes exceed 400 KB limit".to_string());
        }
        atomic_write_bytes(&dir.join("evidence.md"), ev.replace("\r\n", "\n").as_bytes())?;
    }
    if let Some(jd) = req.jd {
        if jd.len() > MAX_SOURCE_BYTES * 2 {
            return Err("JD notes exceed 400 KB limit".to_string());
        }
        atomic_write_bytes(&dir.join("jd.md"), jd.replace("\r\n", "\n").as_bytes())?;
    }

    let snap = if req.auto_snapshot {
        let label = req
            .snapshot_label
            .unwrap_or_else(|| "自动保存快照".to_string());
        create_snapshot_dedup(library_root, id, &label, "auto")?
    } else {
        None
    };

    let raw =
        fs::read_to_string(&meta_path).map_err(|e| format!("Failed reading meta.json: {e}"))?;
    let mut meta: ResumeMeta =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid meta.json: {e}"))?;
    meta.updated_at = now_iso8601_utc();
    meta.snapshot_count = count_snapshots(&dir);
    atomic_write_json(&meta_path, &meta)?;
    Ok((meta, snap))
}

pub fn delete_resume(library_root: &Path, id: &str) -> Result<(), String> {
    let slug = validate_slug(id)?;
    let dir = resume_dir(library_root, &slug)?;
    if !dir.exists() {
        return Err(format!("Resume '{id}' not found"));
    }
    fs::remove_dir_all(&dir).map_err(|e| format!("Failed deleting resume '{id}': {e}"))?;
    let remaining = list_resumes(library_root)?;
    let cfg_path = library_root.join("library.json");
    let prev_active = fs::read_to_string(&cfg_path)
        .ok()
        .and_then(|s| serde_json::from_str::<LibraryConfig>(&s).ok())
        .and_then(|c| c.active_resume_id);
    let next_active = prev_active
        .filter(|cur| cur != &slug && remaining.iter().any(|r| r.id == *cur))
        .or_else(|| remaining.first().map(|r| r.id.clone()));
    let cfg = LibraryConfig {
        schema_version: 1,
        active_resume_id: next_active,
        updated_at: now_iso8601_utc(),
    };
    let _ = atomic_write_json(&cfg_path, &cfg);
    if let Ok(mut docs) = list_docs(library_root) {
        let mut changed = false;
        for doc in &mut docs {
            let before = doc.linked_resume_ids.len();
            doc.linked_resume_ids.retain(|rid| rid != &slug);
            if doc.linked_resume_ids.len() != before {
                changed = true;
            }
        }
        if changed {
            let _ = save_docs_index(library_root, &docs);
        }
    }
    Ok(())
}

pub fn list_snapshots(library_root: &Path, id: &str) -> Result<Vec<SnapshotMeta>, String> {
    let snaps_dir = resume_dir(library_root, id)?.join("snapshots");
    if !snaps_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut list = Vec::new();
    for entry in fs::read_dir(&snaps_dir)
        .map_err(|e| format!("Failed reading snapshots: {e}"))?
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&path)
            && let Ok(meta) = serde_json::from_str::<SnapshotMeta>(&raw)
        {
            list.push(meta);
        }
    }
    list.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
    Ok(list)
}

fn create_snapshot_dedup(
    library_root: &Path,
    id: &str,
    label: &str,
    trigger: &str,
) -> Result<Option<SnapshotMeta>, String> {
    let dir = resume_dir(library_root, id)?;
    let source = fs::read_to_string(dir.join("resume.md"))
        .map_err(|e| format!("Failed reading resume.md: {e}"))?;
    let hash = sha256_hex(source.as_bytes());
    let existing = list_snapshots(library_root, id)?;
    if trigger == "auto"
        && let Some(latest) = existing.first()
        && latest.content_sha256 == hash
    {
        return Ok(None);
    }
    let created = create_snapshot(library_root, id, label, trigger)?;
    if trigger == "auto" {
        prune_auto_snapshots(&dir)?;
    }
    Ok(Some(created))
}

fn prune_auto_snapshots(resume_path: &Path) -> Result<(), String> {
    let snaps_dir = resume_path.join("snapshots");
    let mut autos: Vec<SnapshotMeta> = fs::read_dir(&snaps_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                return None;
            }
            let raw = fs::read_to_string(p).ok()?;
            let meta: SnapshotMeta = serde_json::from_str(&raw).ok()?;
            (meta.trigger == "auto").then_some(meta)
        })
        .collect();
    autos.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
    for stale in autos.into_iter().skip(MAX_AUTO_SNAPSHOTS) {
        let _ = fs::remove_file(snaps_dir.join(format!("{}.json", stale.id)));
        let _ = fs::remove_file(snaps_dir.join(format!("{}.md", stale.id)));
    }
    Ok(())
}

pub fn create_snapshot(
    library_root: &Path,
    id: &str,
    label: &str,
    trigger: &str,
) -> Result<SnapshotMeta, String> {
    let dir = resume_dir(library_root, id)?;
    let meta_path = dir.join("meta.json");
    let raw_meta =
        fs::read_to_string(&meta_path).map_err(|e| format!("Failed reading meta.json: {e}"))?;
    let mut resume_meta: ResumeMeta =
        serde_json::from_str(&raw_meta).map_err(|e| format!("Invalid meta.json: {e}"))?;
    let source = fs::read_to_string(dir.join("resume.md"))
        .map_err(|e| format!("Failed reading resume.md: {e}"))?;

    let snaps_dir = dir.join("snapshots");
    fs::create_dir_all(&snaps_dir).map_err(|e| format!("Failed creating snapshots dir: {e}"))?;

    let hash = sha256_hex(source.as_bytes());
    let stamp = now_millis_stamp();
    let short_hash = &hash[..8];
    let base_snap_id = format!("s{stamp}-{short_hash}");
    let mut snap_id = base_snap_id.clone();
    let mut suffix = 1u32;
    while snaps_dir.join(format!("{snap_id}.json")).exists() {
        snap_id = format!("{base_snap_id}-{suffix}");
        suffix += 1;
    }
    let clean_label = {
        let t = label.trim();
        if t.is_empty() {
            "手动快照".to_string()
        } else {
            t.chars().take(80).collect()
        }
    };

    let snap = SnapshotMeta {
        id: snap_id.clone(),
        created_at: now_iso8601_utc(),
        label: clean_label,
        trigger: trigger.to_string(),
        template_id: resume_meta.template_id.clone(),
        paper: resume_meta.paper.clone(),
        font_size: resume_meta.font_size,
        pages: resume_meta.pages,
        content_sha256: hash,
        char_count: source.chars().count(),
        line_count: source.lines().count(),
    };

    atomic_write_bytes(&snaps_dir.join(format!("{snap_id}.md")), source.as_bytes())?;
    atomic_write_json(&snaps_dir.join(format!("{snap_id}.json")), &snap)?;

    resume_meta.snapshot_count = count_snapshots(&dir);
    atomic_write_json(&meta_path, &resume_meta)?;
    Ok(snap)
}

fn load_version_text(
    library_root: &Path,
    id: &str,
    version_ref: &str,
) -> Result<(String, String), String> {
    let dir = resume_dir(library_root, id)?;
    if version_ref == "current" {
        let text = fs::read_to_string(dir.join("resume.md"))
            .map_err(|e| format!("Failed reading current resume.md: {e}"))?;
        return Ok(("当前草稿".to_string(), text));
    }
    let snap_slug = validate_slug(version_ref)?;
    let snaps_dir = dir.join("snapshots");
    let text = fs::read_to_string(snaps_dir.join(format!("{snap_slug}.md")))
        .map_err(|e| format!("Snapshot '{snap_slug}' not found: {e}"))?;
    let label = fs::read_to_string(snaps_dir.join(format!("{snap_slug}.json")))
        .ok()
        .and_then(|raw| serde_json::from_str::<SnapshotMeta>(&raw).ok())
        .map(|m| format!("{} ({})", m.label, m.created_at))
        .unwrap_or_else(|| snap_slug.clone());
    Ok((label, text))
}

fn build_line_diff(
    from_ref: &str,
    to_ref: &str,
    from_label: String,
    to_label: String,
    from_text: &str,
    to_text: &str,
) -> DiffResult {
    let diff = TextDiff::from_lines(from_text, to_text);
    let mut lines = Vec::new();
    let mut insertions = 0usize;
    let mut deletions = 0usize;
    for change in diff.iter_all_changes() {
        let kind = match change.tag() {
            ChangeTag::Equal => "equal",
            ChangeTag::Insert => {
                insertions += 1;
                "insert"
            }
            ChangeTag::Delete => {
                deletions += 1;
                "delete"
            }
        };
        lines.push(DiffLine {
            kind: kind.to_string(),
            old_line: change.old_index().map(|i| i + 1),
            new_line: change.new_index().map(|i| i + 1),
            text: change.value().trim_end_matches('\n').to_string(),
        });
    }

    DiffResult {
        from_ref: from_ref.to_string(),
        to_ref: to_ref.to_string(),
        from_label,
        to_label,
        insertions,
        deletions,
        lines,
    }
}

pub fn diff_resume_versions(
    library_root: &Path,
    id: &str,
    from_ref: &str,
    to_ref: &str,
) -> Result<DiffResult, String> {
    let (from_label, from_text) = load_version_text(library_root, id, from_ref)?;
    let (to_label, to_text) = load_version_text(library_root, id, to_ref)?;
    Ok(build_line_diff(
        from_ref,
        to_ref,
        from_label,
        to_label,
        &from_text,
        &to_text,
    ))
}

/// Compare the current `resume.md` of any two resumes stored in the local library.
pub fn diff_two_resumes(
    library_root: &Path,
    left_id: &str,
    right_id: &str,
) -> Result<DiffResult, String> {
    if left_id.trim() == right_id.trim() {
        return Err(
            "Cannot diff a resume against itself; use snapshot diff (diff_resume_versions) instead"
                .to_string(),
        );
    }
    let left = get_resume(library_root, left_id)?;
    let right = get_resume(library_root, right_id)?;
    Ok(build_line_diff(
        &left.meta.id,
        &right.meta.id,
        format!("{} ({})", left.meta.title, left.meta.id),
        format!("{} ({})", right.meta.title, right.meta.id),
        &left.source,
        &right.source,
    ))
}

/// Clone an existing resume as a role-tailored copy carrying its source, evidence ledger,
/// template settings, and avatar while attaching a new target role/company/tags and JD.
pub fn tailor_resume_from_base(
    library_root: &Path,
    skill_dir: &Path,
    req: TailorResumeRequest,
) -> Result<ResumeDetail, String> {
    let title = req.title.trim().to_string();
    if title.is_empty() || title.len() > 120 {
        return Err("Tailored resume title must be 1–120 characters".to_string());
    }
    let base = get_resume(library_root, &req.source_id)?;
    let duplicated = duplicate_resume(library_root, &req.source_id, Some(&title))?;
    let mut merged_tags = base.meta.tags.clone();
    for tag in req.tags {
        let trimmed = tag.trim();
        if !trimmed.is_empty()
            && !merged_tags
                .iter()
                .any(|t| t.eq_ignore_ascii_case(trimmed))
        {
            merged_tags.push(trimmed.to_string());
        }
    }
    let _ = update_resume_meta(
        library_root,
        skill_dir,
        &duplicated.meta.id,
        UpdateResumeMetaRequest {
            title: Some(title),
            target_role: Some(req.target_role.trim().to_string()),
            company: Some(req.company.trim().to_string()),
            tags: Some(merged_tags),
            ..Default::default()
        },
    )?;
    if !req.jd.trim().is_empty() {
        let _ = save_resume_content(
            library_root,
            &duplicated.meta.id,
            SaveResumeRequest {
                source: duplicated.source.clone(),
                evidence: None,
                jd: Some(req.jd.replace("\r\n", "\n")),
                auto_snapshot: false,
                snapshot_label: None,
            },
        )?;
    }
    let _ = create_snapshot(
        library_root,
        &duplicated.meta.id,
        &format!("基于「{}」定制", base.meta.title),
        "manual",
    );
    get_resume(library_root, &duplicated.meta.id)
}

pub fn restore_snapshot(
    library_root: &Path,
    id: &str,
    snapshot_id: &str,
) -> Result<ResumeDetail, String> {
    let dir = resume_dir(library_root, id)?;
    let snap_slug = validate_slug(snapshot_id)?;
    let snaps_dir = dir.join("snapshots");
    let snap_text = fs::read_to_string(snaps_dir.join(format!("{snap_slug}.md")))
        .map_err(|e| format!("Snapshot '{snap_slug}' not found: {e}"))?;
    let snap_meta_raw = fs::read_to_string(snaps_dir.join(format!("{snap_slug}.json")))
        .map_err(|e| format!("Snapshot metadata '{snap_slug}' not found: {e}"))?;
    let snap_meta: SnapshotMeta = serde_json::from_str(&snap_meta_raw)
        .map_err(|e| format!("Corrupt snapshot metadata: {e}"))?;

    // Safety backup before overwriting current draft
    let _ = create_snapshot(
        library_root,
        id,
        &format!("恢复前自动备份（目标：{}）", snap_meta.label),
        "pre_restore",
    )?;

    atomic_write_bytes(&dir.join("resume.md"), snap_text.as_bytes())?;

    let meta_path = dir.join("meta.json");
    let raw_meta =
        fs::read_to_string(&meta_path).map_err(|e| format!("Failed reading meta.json: {e}"))?;
    let mut meta: ResumeMeta =
        serde_json::from_str(&raw_meta).map_err(|e| format!("Invalid meta.json: {e}"))?;
    meta.template_id = snap_meta.template_id;
    meta.paper = snap_meta.paper;
    meta.font_size = snap_meta.font_size;
    meta.pages = snap_meta.pages;
    meta.updated_at = now_iso8601_utc();
    meta.snapshot_count = count_snapshots(&dir);
    atomic_write_json(&meta_path, &meta)?;

    get_resume(library_root, id)
}

pub fn set_resume_avatar(
    library_root: &Path,
    id: &str,
    source_path: &Path,
) -> Result<ResumeMeta, String> {
    let dir = resume_dir(library_root, id)?;
    if !dir.join("meta.json").is_file() {
        return Err(format!("Resume '{id}' not found"));
    }
    let ext = validate_avatar_asset(source_path)?;
    let filename = format!("avatar{ext}");
    let dest = dir.join(&filename);
    fs::copy(source_path, &dest).map_err(|e| format!("Failed copying avatar: {e}"))?;

    let meta_path = dir.join("meta.json");
    let raw = fs::read_to_string(&meta_path).map_err(|e| format!("Failed reading meta: {e}"))?;
    let mut meta: ResumeMeta =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid meta: {e}"))?;
    meta.avatar = Some(filename);
    meta.updated_at = now_iso8601_utc();
    atomic_write_json(&meta_path, &meta)?;
    Ok(meta)
}

pub fn build_library_resume(
    library_root: &Path,
    skill_dir: &Path,
    tool_workspace: &Path,
    id: &str,
    engine: EngineChoice,
    only_cached: bool,
) -> Result<BuildOutcome, String> {
    let dir = resume_dir(library_root, id)?;
    let detail = get_resume(library_root, id)?;
    let avatar = detail.meta.avatar.as_ref().map(|a| dir.join(a));
    let opts = BuildOptions {
        skill_dir: skill_dir.to_path_buf(),
        workspace: tool_workspace.to_path_buf(),
        source: dir.join("resume.md"),
        output: dir.join("build"),
        engine,
        pages: detail.meta.pages,
        font_size: detail.meta.font_size,
        template_id: detail.meta.template_id.clone(),
        paper: PaperSize::parse(&detail.meta.paper)?,
        avatar: avatar.filter(|p| p.is_file()),
        only_cached,
        bundle: DEFAULT_TECTONIC_BUNDLE.to_string(),
        dpi: DEFAULT_PREVIEW_DPI,
        timeout_secs: DEFAULT_BUILD_TIMEOUT_SECS,
    };

    let outcome = build_resume(&opts)?;
    let meta_path = dir.join("meta.json");
    if let Ok(raw) = fs::read_to_string(&meta_path)
        && let Ok(mut meta) = serde_json::from_str::<ResumeMeta>(&raw)
    {
        meta.last_build_passed = Some(outcome.report.passed);
        meta.last_build_at = Some(now_iso8601_utc());
        let _ = atomic_write_json(&meta_path, &meta);
    }
    Ok(outcome)
}

pub fn export_resume_bundle(
    library_root: &Path,
    id: &str,
    dest_zip: &Path,
) -> Result<PathBuf, String> {
    let dir = resume_dir(library_root, id)?;
    if !dir.join("meta.json").is_file() {
        return Err(format!("Resume '{id}' not found"));
    }
    if let Some(parent) = dest_zip.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating export directory: {e}"))?;
    }
    let file =
        fs::File::create(dest_zip).map_err(|e| format!("Failed creating zip archive: {e}"))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let candidates: Vec<(PathBuf, String)> = vec![
        (dir.join("resume.md"), "resume.md".to_string()),
        (dir.join("evidence.md"), "evidence.md".to_string()),
        (dir.join("jd.md"), "jd.md".to_string()),
        (dir.join("meta.json"), "meta.json".to_string()),
        (dir.join("build/resume.tex"), "build/resume.tex".to_string()),
        (dir.join("build/resume.pdf"), "build/resume.pdf".to_string()),
        (
            dir.join("build/verification.json"),
            "build/verification.json".to_string(),
        ),
    ];

    for (src, name) in candidates {
        if src.is_file() {
            let bytes = fs::read(&src)
                .map_err(|e| format!("Failed reading {} for export: {e}", src.display()))?;
            zip.start_file(name, opts)
                .map_err(|e| format!("Zip write error: {e}"))?;
            zip.write_all(&bytes)
                .map_err(|e| format!("Zip write error: {e}"))?;
        }
    }

    let build_dir = dir.join("build");
    if build_dir.is_dir() {
        for entry in fs::read_dir(&build_dir).into_iter().flatten().flatten() {
            let p = entry.path();
            if let Some(name) = p.file_name().and_then(|n| n.to_str())
                && name.starts_with("preview-")
                && name.ends_with(".png")
            {
                let bytes = fs::read(&p).map_err(|e| format!("Failed reading preview PNG: {e}"))?;
                zip.start_file(format!("build/{name}"), opts)
                    .map_err(|e| format!("Zip write error: {e}"))?;
                zip.write_all(&bytes)
                    .map_err(|e| format!("Zip write error: {e}"))?;
            }
        }
    }

    zip.finish().map_err(|e| format!("Zip finish error: {e}"))?;
    Ok(dest_zip.to_path_buf())
}

// =========================================================================
// Personal Reference & Work Documents Hub (`docs/`)
// =========================================================================

pub fn list_docs(library_root: &Path) -> Result<Vec<LibraryDoc>, String> {
    let idx = docs_index_path(library_root);
    if !idx.is_file() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&idx).map_err(|e| format!("Failed reading docs index: {e}"))?;
    let mut docs: Vec<LibraryDoc> =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid docs/index.json: {e}"))?;
    docs.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
    Ok(docs)
}

fn save_docs_index(library_root: &Path, docs: &[LibraryDoc]) -> Result<(), String> {
    atomic_write_json(&docs_index_path(library_root), &docs)
}

pub fn import_doc_file(
    library_root: &Path,
    source_path: &Path,
    title: Option<&str>,
    category: &str,
    notes: &str,
    tags: &[String],
) -> Result<LibraryDoc, String> {
    if !source_path.is_file() {
        return Err(format!(
            "Document file not found: {}",
            source_path.display()
        ));
    }
    let meta = fs::metadata(source_path)
        .map_err(|e| format!("Failed reading metadata for {}: {e}", source_path.display()))?;
    if meta.len() as usize > MAX_DOC_BYTES {
        return Err("Document exceeds 25 MB limit".to_string());
    }
    let original_name = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("document.txt")
        .to_string();
    let bytes =
        fs::read(source_path).map_err(|e| format!("Failed reading {}: {e}", source_path.display()))?;
    import_doc_bytes(library_root, &original_name, &bytes, title, category, notes, tags)
}

pub fn import_doc_bytes(
    library_root: &Path,
    original_name: &str,
    bytes: &[u8],
    title: Option<&str>,
    category: &str,
    notes: &str,
    tags: &[String],
) -> Result<LibraryDoc, String> {
    if bytes.is_empty() {
        return Err("Document file is empty".to_string());
    }
    if bytes.len() > MAX_DOC_BYTES {
        return Err("Document exceeds 25 MB limit".to_string());
    }
    let cat = validate_category(category)?;
    let ext = Path::new(original_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let (kind, canonical_ext) = match ext.as_str() {
        "pdf" => {
            hayro_syntax::Pdf::new(Arc::new(bytes.to_vec()))
                .map_err(|_| "Invalid or corrupted PDF document".to_string())?;
            ("pdf", "pdf")
        }
        "png" => {
            let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
            decoder
                .read_info()
                .map_err(|e| format!("Invalid PNG image: {e}"))?;
            ("image", "png")
        }
        "jpg" | "jpeg" => {
            let mut dec = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(bytes));
            dec.decode_headers()
                .map_err(|e| format!("Invalid JPEG image: {e:?}"))?;
            ("image", "jpg")
        }
        "svg" => {
            validate_svg(bytes)?;
            ("svg", "svg")
        }
        "md" | "markdown" => {
            std::str::from_utf8(bytes)
                .map_err(|_| "Markdown document must be valid UTF-8".to_string())?;
            ("markdown", "md")
        }
        "txt" => {
            std::str::from_utf8(bytes)
                .map_err(|_| "Text document must be valid UTF-8".to_string())?;
            ("text", "txt")
        }
        _ => {
            return Err(format!(
                "Unsupported document extension '.{ext}'; allowed: pdf, png, jpg, svg, md, txt"
            ));
        }
    };

    fs::create_dir_all(library_root.join("docs/files"))
        .map_err(|e| format!("Failed creating docs/files dir: {e}"))?;
    fs::create_dir_all(library_root.join("docs/previews"))
        .map_err(|e| format!("Failed creating docs/previews dir: {e}"))?;

    let display_title = title
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            Path::new(original_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("未命名文档")
                .to_string()
        });
    let doc_id = validate_slug(&derive_slug(&display_title, "doc"))?;
    let stored_filename = format!("{doc_id}.{canonical_ext}");
    let dest_path = library_root.join("docs/files").join(&stored_filename);
    atomic_write_bytes(&dest_path, bytes)?;

    let hash = sha256_hex(bytes);
    let now = now_iso8601_utc();
    let doc = LibraryDoc {
        id: doc_id.clone(),
        title: display_title,
        category: cat,
        filename: stored_filename,
        original_name: original_name.to_string(),
        kind: kind.to_string(),
        bytes: bytes.len() as u64,
        sha256: hash,
        tags: normalize_tags(tags),
        notes: notes.trim().to_string(),
        linked_resume_ids: Vec::new(),
        created_at: now.clone(),
        updated_at: now,
    };

    let mut docs = list_docs(library_root)?;
    docs.push(doc.clone());
    save_docs_index(library_root, &docs)?;
    Ok(doc)
}

pub fn read_doc_preview(library_root: &Path, doc_id: &str) -> Result<DocPreview, String> {
    let slug = validate_slug(doc_id)?;
    let docs = list_docs(library_root)?;
    let doc = docs
        .into_iter()
        .find(|d| d.id == slug)
        .ok_or_else(|| format!("Document '{slug}' not found"))?;
    let file_path = library_root.join("docs/files").join(&doc.filename);
    if !file_path.is_file() {
        return Err(format!("Stored file missing for document '{slug}'"));
    }

    let mut text_content = None;
    let mut preview_images = Vec::new();
    let mut page_count = None;

    match doc.kind.as_str() {
        "markdown" | "text" | "svg" => {
            text_content = fs::read_to_string(&file_path).ok();
            if doc.kind == "svg" {
                preview_images.push(file_path.to_string_lossy().to_string());
            }
        }
        "image" => {
            preview_images.push(file_path.to_string_lossy().to_string());
        }
        "pdf" => {
            let prefix = library_root
                .join("docs/previews")
                .join(format!("{}-page", doc.id));
            let rendered = render_pdf_to_pngs(&file_path, &prefix, 130.0)?;
            page_count = Some(rendered.len());
            preview_images = rendered
                .into_iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect();
        }
        _ => {}
    }

    Ok(DocPreview {
        doc,
        file_path: file_path.to_string_lossy().to_string(),
        text_content,
        preview_images,
        page_count,
    })
}

pub fn update_doc_meta(
    library_root: &Path,
    doc_id: &str,
    patch: UpdateDocMetaRequest,
) -> Result<LibraryDoc, String> {
    let slug = validate_slug(doc_id)?;
    let mut docs = list_docs(library_root)?;
    let doc = docs
        .iter_mut()
        .find(|d| d.id == slug)
        .ok_or_else(|| format!("Document '{slug}' not found"))?;
    if let Some(title) = patch.title {
        let t = title.trim().to_string();
        if t.is_empty() || t.len() > 120 {
            return Err("Document title must be 1–120 characters".to_string());
        }
        doc.title = t;
    }
    if let Some(cat) = patch.category {
        doc.category = validate_category(&cat)?;
    }
    if let Some(tags) = patch.tags {
        doc.tags = normalize_tags(&tags);
    }
    if let Some(notes) = patch.notes {
        doc.notes = notes.trim().to_string();
    }
    if let Some(links) = patch.linked_resume_ids {
        let mut clean = Vec::new();
        for rid in links {
            clean.push(validate_slug(&rid)?);
        }
        doc.linked_resume_ids = clean;
    }
    doc.updated_at = now_iso8601_utc();
    let updated = doc.clone();
    save_docs_index(library_root, &docs)?;
    Ok(updated)
}

pub fn delete_doc(library_root: &Path, doc_id: &str) -> Result<(), String> {
    let slug = validate_slug(doc_id)?;
    let mut docs = list_docs(library_root)?;
    let pos = docs
        .iter()
        .position(|d| d.id == slug)
        .ok_or_else(|| format!("Document '{slug}' not found"))?;
    let removed = docs.remove(pos);
    let _ = fs::remove_file(library_root.join("docs/files").join(&removed.filename));
    let previews_dir = library_root.join("docs/previews");
    if previews_dir.is_dir() {
        let prefix = format!("{}-page-", removed.id);
        for entry in fs::read_dir(&previews_dir).into_iter().flatten().flatten() {
            if let Some(name) = entry.file_name().to_str()
                && name.starts_with(&prefix)
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    save_docs_index(library_root, &docs)?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeHealthItem {
    pub id: String,
    pub title: String,
    pub template_id: String,
    pub template_valid: bool,
    pub lint_valid: bool,
    pub lint_errors: usize,
    pub lint_warnings: usize,
    pub placeholder_count: usize,
    pub unbacked_claim_count: usize,
    pub total_claims: usize,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocHealthItem {
    pub id: String,
    pub title: String,
    pub filename: String,
    pub file_exists: bool,
    pub sha256_valid: bool,
    pub dangling_resume_links: Vec<String>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryHealthReport {
    pub healthy: bool,
    pub total_resumes: usize,
    pub healthy_resumes: usize,
    pub total_docs: usize,
    pub healthy_docs: usize,
    pub total_issues: usize,
    pub total_unbacked_claims: usize,
    pub resumes: Vec<ResumeHealthItem>,
    pub docs: Vec<DocHealthItem>,
}

/// Audit every resume and reference document in the local library for Markdown syntax errors,
/// unknown templates, leftover placeholders, unbacked numeric claims, missing/corrupted doc
/// files (SHA-256 verification), and dangling resume-to-doc links.
pub fn check_library_health(
    library_root: &Path,
    skill_dir: &Path,
) -> Result<LibraryHealthReport, String> {
    let resumes_meta = list_resumes(library_root)?;
    let docs_meta = list_docs(library_root)?;
    let known_logos = known_logo_ids(skill_dir)?;
    let resume_id_set: BTreeSet<String> = resumes_meta.iter().map(|r| r.id.clone()).collect();

    let mut resume_reports = Vec::with_capacity(resumes_meta.len());
    let mut healthy_resumes = 0usize;
    let mut total_issues = 0usize;
    let mut total_unbacked_claims = 0usize;

    for meta in &resumes_meta {
        let mut issues = Vec::new();
        let detail = match get_resume(library_root, &meta.id) {
            Ok(d) => d,
            Err(err) => {
                issues.push(format!("Failed reading resume detail: {err}"));
                total_issues += issues.len();
                resume_reports.push(ResumeHealthItem {
                    id: meta.id.clone(),
                    title: meta.title.clone(),
                    template_id: meta.template_id.clone(),
                    template_valid: false,
                    lint_valid: false,
                    lint_errors: 1,
                    lint_warnings: 0,
                    placeholder_count: 0,
                    unbacked_claim_count: 0,
                    total_claims: 0,
                    issues,
                });
                continue;
            }
        };

        let tpl_res = get_template(skill_dir, &detail.meta.template_id);
        let template_valid = tpl_res.is_ok();
        let paper = match PaperSize::parse(&detail.meta.paper) {
            Ok(p) => p,
            Err(err) => {
                issues.push(format!("Invalid paper setting '{}': {err}", detail.meta.paper));
                PaperSize::A4
            }
        };
        if let Some(ref avatar_name) = detail.meta.avatar {
            let trimmed = avatar_name.trim();
            if !trimmed.is_empty()
                && let Ok(rdir) = resume_dir(library_root, &detail.meta.id)
                && !rdir.join(trimmed).is_file()
            {
                issues.push(format!("Declared avatar file missing: {trimmed}"));
            }
        }
        let (lint_valid, lint_errors, lint_warnings) = match tpl_res {
            Ok(spec) => {
                let rep = lint_markdown(
                    &detail.source,
                    &spec,
                    detail.meta.font_size,
                    paper,
                    &known_logos,
                );
                for err in &rep.errors {
                    issues.push(format!("Lint error [{}]: {}", err.code, err.message));
                }
                (rep.valid, rep.errors.len(), rep.warnings.len())
            }
            Err(err) => {
                issues.push(format!("Invalid template '{}': {err}", detail.meta.template_id));
                (false, 1, 0)
            }
        };

        let ev = audit_evidence_claims(&detail.source, &detail.evidence);
        for ph in &ev.placeholders {
            issues.push(format!("Unconfirmed placeholder '{}' at L{}", ph.marker, ph.line));
        }
        total_unbacked_claims += ev.unbacked_claims.len();

        if issues.is_empty() {
            healthy_resumes += 1;
        } else {
            total_issues += issues.len();
        }

        resume_reports.push(ResumeHealthItem {
            id: detail.meta.id,
            title: detail.meta.title,
            template_id: detail.meta.template_id,
            template_valid,
            lint_valid,
            lint_errors,
            lint_warnings,
            placeholder_count: ev.placeholders.len(),
            unbacked_claim_count: ev.unbacked_claims.len(),
            total_claims: ev.total_claims,
            issues,
        });
    }

    let mut doc_reports = Vec::with_capacity(docs_meta.len());
    let mut healthy_docs = 0usize;

    for doc in &docs_meta {
        let mut issues = Vec::new();
        let file_path = library_root.join("docs/files").join(&doc.filename);
        let file_exists = file_path.is_file();
        let sha256_valid = if file_exists {
            match fs::read(&file_path) {
                Ok(bytes) => {
                    let actual = sha256_hex(&bytes);
                    if actual == doc.sha256 {
                        true
                    } else {
                        issues.push(format!(
                            "SHA-256 mismatch for '{}' (expected {}..., got {}...)",
                            doc.filename,
                            &doc.sha256[..doc.sha256.len().min(12)],
                            &actual[..actual.len().min(12)]
                        ));
                        false
                    }
                }
                Err(err) => {
                    issues.push(format!("Failed reading doc file '{}': {err}", doc.filename));
                    false
                }
            }
        } else {
            issues.push(format!("Stored file missing: docs/files/{}", doc.filename));
            false
        };

        let dangling_resume_links: Vec<String> = doc
            .linked_resume_ids
            .iter()
            .filter(|rid| !resume_id_set.contains(*rid))
            .cloned()
            .collect();
        if !dangling_resume_links.is_empty() {
            issues.push(format!(
                "Dangling resume link(s): {}",
                dangling_resume_links.join(", ")
            ));
        }

        if issues.is_empty() {
            healthy_docs += 1;
        } else {
            total_issues += issues.len();
        }

        doc_reports.push(DocHealthItem {
            id: doc.id.clone(),
            title: doc.title.clone(),
            filename: doc.filename.clone(),
            file_exists,
            sha256_valid,
            dangling_resume_links,
            issues,
        });
    }

    Ok(LibraryHealthReport {
        healthy: total_issues == 0,
        total_resumes: resume_reports.len(),
        healthy_resumes,
        total_docs: doc_reports.len(),
        healthy_docs,
        total_issues,
        total_unbacked_claims,
        resumes: resume_reports,
        docs: doc_reports,
    })
}
