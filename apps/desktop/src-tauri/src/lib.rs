use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;

use latex_resume_core::ats::{AtsMatchReport, analyze_ats_match};
use latex_resume_core::backup::{
    BackupExportReport, BackupRestoreReport, ConflictStrategy, export_library_backup,
    restore_library_backup,
};
use latex_resume_core::build::EngineChoice;
use latex_resume_core::evidence::{EvidenceAuditReport, audit_evidence_claims};
use latex_resume_core::export::{export_ats_text, export_standalone_html};
use latex_resume_core::import::{
    ImportResumeRequest, ImportResumeResult, import_resume_into_library,
};
use latex_resume_core::library::{
    CreateResumeRequest, DiffResult, DocPreview, LibraryDoc, ResumeDetail, ResumeMeta,
    SaveResumeRequest, SnapshotMeta, TailorResumeRequest, UpdateDocMetaRequest,
    UpdateResumeMetaRequest, build_library_resume, create_resume, create_snapshot, delete_doc,
    delete_resume, diff_resume_versions, diff_two_resumes, duplicate_resume, ensure_library,
    export_resume_bundle, get_resume, import_doc_bytes, import_doc_file, list_docs, list_resumes,
    read_doc_preview, restore_snapshot, save_resume_content, set_active_resume, set_resume_avatar,
    tailor_resume_from_base, update_doc_meta, update_resume_meta,
};
use latex_resume_core::logos::{
    add_custom_logo, known_logo_ids, load_catalogue, resolve_logo_path, svg_aspect_ratio,
};
use latex_resume_core::markdown::{LintReport, convert_markdown, lint_markdown};
use latex_resume_core::redact::{RedactionOptions, RedactionReport, redact_resume_markdown};
use latex_resume_core::setup::{DoctorReport, diagnose, ensure_engine, ensure_fonts};
use latex_resume_core::skill::resolve_skill_dir;
use latex_resume_core::templates::{PaperSize, TemplateApiItem, get_template, load_registry};
use latex_resume_core::verify::VerificationReport;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DesktopPreferences {
    pub theme: String,          // "system" | "light" | "dark"
    pub auto_save_ms: u64,      // 300..=3000
    pub default_paper: String,  // "a4" | "letter"
    pub default_engine: String, // "auto" | "tectonic" | "xelatex"
}

impl Default for DesktopPreferences {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            auto_save_ms: 650,
            default_paper: "a4".to_string(),
            default_engine: "auto".to_string(),
        }
    }
}

impl DesktopPreferences {
    pub fn validated(self) -> Result<Self, String> {
        let theme = self.theme.trim().to_ascii_lowercase();
        if !matches!(theme.as_str(), "system" | "light" | "dark") {
            return Err(format!("Unsupported theme '{theme}'"));
        }
        let default_paper = self.default_paper.trim().to_ascii_lowercase();
        if !matches!(default_paper.as_str(), "a4" | "letter") {
            return Err(format!("Unsupported default paper '{default_paper}'"));
        }
        let default_engine = self.default_engine.trim().to_ascii_lowercase();
        if !matches!(default_engine.as_str(), "auto" | "tectonic" | "xelatex") {
            return Err(format!("Unsupported TeX engine '{default_engine}'"));
        }
        Ok(Self {
            theme,
            auto_save_ms: self.auto_save_ms.clamp(300, 3000),
            default_paper,
            default_engine,
        })
    }

    fn engine_choice(&self) -> EngineChoice {
        match self.default_engine.as_str() {
            "tectonic" => EngineChoice::Tectonic,
            "xelatex" => EngineChoice::XeLaTeX,
            _ => EngineChoice::Auto,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct DesktopPersistedConfig {
    library_root: Option<String>,
    #[serde(default)]
    preferences: DesktopPreferences,
}

struct DesktopRuntime {
    app_data_dir: PathBuf,
    skill_dir: PathBuf,
    tool_workspace: PathBuf,
    library_root: PathBuf,
    preferences: DesktopPreferences,
}

struct AppState {
    runtime: Mutex<DesktopRuntime>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogoApiItem {
    pub id: String,
    pub name: String,
    pub english_name: Option<String>,
    pub aliases: Vec<String>,
    pub category: String,
    pub storage: String,
    pub file: String,
    pub custom: bool,
    pub aspect_ratio: f64,
    pub data_url: String,
}

#[derive(Debug, Serialize)]
pub struct BootstrapPayload {
    pub version: &'static str,
    pub library_root: String,
    pub skill_dir: String,
    pub preferences: DesktopPreferences,
    pub doctor: DoctorReport,
    pub templates: Vec<TemplateApiItem>,
    pub logos: Vec<LogoApiItem>,
    pub resumes: Vec<ResumeMeta>,
    pub active_resume_id: Option<String>,
    pub active_resume: Option<ResumeDetail>,
    pub docs: Vec<LibraryDoc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildResponse {
    pub ok: bool,
    pub report: VerificationReport,
    pub preview_data_urls: Vec<String>,
    pub pdf_path: String,
    pub tex_path: String,
    pub meta: ResumeMeta,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaveResponse {
    pub meta: ResumeMeta,
    pub snapshot: Option<SnapshotMeta>,
    pub lint: LintReport,
}

fn copy_dir_missing_or_newer(src: &Path, dst: &Path, skip_names: &[&str]) -> Result<(), String> {
    if !src.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dst).map_err(|e| format!("Failed creating {}: {e}", dst.display()))?;
    for entry in fs::read_dir(src)
        .map_err(|e| format!("Failed reading {}: {e}", src.display()))?
        .flatten()
    {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if skip_names.iter().any(|s| *s == name_str) {
            continue;
        }
        let from = entry.path();
        let to = dst.join(&name);
        if from.is_dir() {
            copy_dir_missing_or_newer(&from, &to, skip_names)?;
        } else if from.is_file() {
            let should_copy = !to.is_file()
                || fs::metadata(&from).ok().and_then(|m| m.modified().ok())
                    > fs::metadata(&to).ok().and_then(|m| m.modified().ok());
            if should_copy {
                fs::copy(&from, &to)
                    .map_err(|e| format!("Failed syncing resource {}: {e}", from.display()))?;
            }
        }
    }
    Ok(())
}

fn init_runtime(app: &tauri::AppHandle) -> Result<DesktopRuntime, String> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("latex-resume-studio"));
    fs::create_dir_all(&app_data_dir)
        .map_err(|e| format!("Failed creating app data dir: {e}"))?;

    // Prefer repo checkout in dev mode; in packaged bundles sync read-only resources to writable app_data_dir/skill-runtime
    let (skill_dir, tool_workspace, default_library) =
        if let Ok(repo_skill) = resolve_skill_dir(None) {
            let repo_root = repo_skill
                .parent()
                .and_then(|p| p.parent())
                .unwrap_or(&app_data_dir)
                .to_path_buf();
            let lib = repo_root.join("private/library");
            (repo_skill, repo_root, lib)
        } else if let Ok(res_dir) = app.path().resource_dir() {
            let bundled = res_dir.join("skills/latex-resume");
            let writable_skill = app_data_dir.join("skill-runtime");
            copy_dir_missing_or_newer(&bundled, &writable_skill, &["fonts", "custom", "local"])?;
            fs::create_dir_all(writable_skill.join("assets/fonts")).ok();
            fs::create_dir_all(writable_skill.join("assets/logos/custom")).ok();
            let runtime_ws = app_data_dir.join("runtime");
            fs::create_dir_all(&runtime_ws).ok();
            (writable_skill, runtime_ws, app_data_dir.join("library"))
        } else {
            return Err("Could not locate bundled latex-resume skill assets".to_string());
        };

    let cfg_path = app_data_dir.join("desktop-config.json");
    let persisted = fs::read_to_string(&cfg_path)
        .ok()
        .and_then(|s| serde_json::from_str::<DesktopPersistedConfig>(&s).ok())
        .unwrap_or_default();

    let library_root = persisted
        .library_root
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(default_library);

    let preferences = persisted.preferences.validated().unwrap_or_default();

    ensure_library(&library_root, &skill_dir)?;

    Ok(DesktopRuntime {
        app_data_dir,
        skill_dir,
        tool_workspace,
        library_root,
        preferences,
    })
}

fn encode_file_as_data_url(path: &Path) -> Result<String, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        _ => return Err(format!("Unsupported inline preview extension '.{ext}'")),
    };
    let bytes =
        fs::read(path).map_err(|e| format!("Failed reading preview asset {}: {e}", path.display()))?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:{mime};base64,{b64}"))
}

pub fn is_allowed_preview_path(path: &Path, allowed_roots: &[&Path]) -> bool {
    let Ok(canon) = path.canonicalize() else {
        return false;
    };
    allowed_roots.iter().any(|root| {
        root.canonicalize()
            .map(|r| canon.starts_with(r))
            .unwrap_or(false)
    })
}

fn load_logo_api_items(skill_dir: &Path) -> Result<Vec<LogoApiItem>, String> {
    let cat = load_catalogue(skill_dir)?;
    let mut out = Vec::with_capacity(cat.len());
    for entry in cat.into_values() {
        let (aspect_ratio, data_url) = match resolve_logo_path(skill_dir, &entry.file) {
            Ok((_p, raw)) => {
                let ratio = svg_aspect_ratio(&raw);
                let b64 = base64::engine::general_purpose::STANDARD.encode(raw);
                (ratio, format!("data:image/svg+xml;base64,{b64}"))
            }
            Err(_) => (1.0, String::new()),
        };
        out.push(LogoApiItem {
            id: entry.id,
            name: entry.name,
            english_name: entry.english_name,
            aliases: entry.aliases,
            category: entry.category.unwrap_or_default(),
            storage: entry.storage,
            file: entry.file,
            custom: entry.custom,
            aspect_ratio,
            data_url,
        });
    }
    Ok(out)
}

#[tauri::command]
fn bootstrap_app(state: State<'_, AppState>) -> Result<BootstrapPayload, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let cfg = ensure_library(&rt.library_root, &rt.skill_dir)?;
    let doctor = diagnose(&rt.skill_dir, &rt.tool_workspace);
    let templates = load_registry(&rt.skill_dir)?
        .iter()
        .map(|t| t.to_api_item())
        .collect();
    let logos = load_logo_api_items(&rt.skill_dir)?;
    let resumes = list_resumes(&rt.library_root)?;
    let active_id = cfg
        .active_resume_id
        .filter(|id| resumes.iter().any(|r| r.id == *id))
        .or_else(|| resumes.first().map(|r| r.id.clone()));
    let active_resume = match &active_id {
        Some(id) => Some(get_resume(&rt.library_root, id)?),
        None => None,
    };
    let docs = list_docs(&rt.library_root)?;

    Ok(BootstrapPayload {
        version: env!("CARGO_PKG_VERSION"),
        library_root: rt.library_root.to_string_lossy().to_string(),
        skill_dir: rt.skill_dir.to_string_lossy().to_string(),
        preferences: rt.preferences.clone(),
        doctor,
        templates,
        logos,
        resumes,
        active_resume_id: active_id,
        active_resume,
        docs,
    })
}

impl Clone for DesktopRuntime {
    fn clone(&self) -> Self {
        Self {
            app_data_dir: self.app_data_dir.clone(),
            skill_dir: self.skill_dir.clone(),
            tool_workspace: self.tool_workspace.clone(),
            library_root: self.library_root.clone(),
            preferences: self.preferences.clone(),
        }
    }
}

fn persist_desktop_config(rt: &DesktopRuntime) {
    let cfg = DesktopPersistedConfig {
        library_root: Some(rt.library_root.to_string_lossy().to_string()),
        preferences: rt.preferences.clone(),
    };
    let cfg_path = rt.app_data_dir.join("desktop-config.json");
    let _ = fs::write(
        cfg_path,
        format!("{}\n", serde_json::to_string_pretty(&cfg).unwrap()),
    );
}

#[tauri::command]
async fn run_environment_setup(state: State<'_, AppState>) -> Result<DoctorReport, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    tauri::async_runtime::spawn_blocking(move || {
        ensure_engine(&rt.skill_dir, &rt.tool_workspace)?;
        ensure_fonts(&rt.skill_dir, &rt.tool_workspace)?;
        Ok(diagnose(&rt.skill_dir, &rt.tool_workspace))
    })
    .await
    .map_err(|e| format!("Setup task failed: {e}"))?
}

#[tauri::command]
fn set_library_directory(
    state: State<'_, AppState>,
    new_dir: String,
) -> Result<BootstrapPayload, String> {
    let path = PathBuf::from(new_dir.trim());
    if path.as_os_str().is_empty() {
        return Err("Library directory cannot be empty".to_string());
    }
    {
        let mut rt = state.runtime.lock().map_err(|_| "State poisoned")?;
        ensure_library(&path, &rt.skill_dir)?;
        rt.library_root = path.clone();
        persist_desktop_config(&rt);
    }
    bootstrap_app(state)
}

#[tauri::command]
fn update_desktop_preferences(
    state: State<'_, AppState>,
    preferences: DesktopPreferences,
) -> Result<DesktopPreferences, String> {
    let validated = preferences.validated()?;
    let mut rt = state.runtime.lock().map_err(|_| "State poisoned")?;
    rt.preferences = validated.clone();
    persist_desktop_config(&rt);
    Ok(validated)
}

#[tauri::command]
fn export_full_library_backup(
    state: State<'_, AppState>,
    dest_zip: String,
) -> Result<BackupExportReport, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    export_library_backup(&rt.library_root, Path::new(&dest_zip))
}

#[tauri::command]
fn restore_full_library_backup(
    state: State<'_, AppState>,
    zip_path: String,
    strategy: String,
) -> Result<BackupRestoreReport, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let policy = ConflictStrategy::parse(&strategy)?;
    restore_library_backup(&rt.library_root, &rt.skill_dir, Path::new(&zip_path), policy)
}

#[tauri::command]
fn list_library_resumes(state: State<'_, AppState>) -> Result<Vec<ResumeMeta>, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    list_resumes(&rt.library_root)
}

#[tauri::command]
fn open_library_resume(state: State<'_, AppState>, id: String) -> Result<ResumeDetail, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let _ = set_active_resume(&rt.library_root, &id);
    get_resume(&rt.library_root, &id)
}

#[tauri::command]
fn create_library_resume(
    state: State<'_, AppState>,
    req: CreateResumeRequest,
) -> Result<ResumeDetail, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    create_resume(&rt.library_root, &rt.skill_dir, req)
}

#[tauri::command]
fn duplicate_library_resume(
    state: State<'_, AppState>,
    id: String,
    new_title: Option<String>,
) -> Result<ResumeDetail, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    duplicate_resume(&rt.library_root, &id, new_title.as_deref())
}

#[tauri::command]
fn update_library_resume_meta(
    state: State<'_, AppState>,
    id: String,
    patch: UpdateResumeMetaRequest,
) -> Result<ResumeMeta, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    update_resume_meta(&rt.library_root, &rt.skill_dir, &id, patch)
}

#[tauri::command]
fn save_library_resume(
    state: State<'_, AppState>,
    id: String,
    req: SaveResumeRequest,
) -> Result<SaveResponse, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let source_for_lint = req.source.clone();
    let (meta, snapshot) = save_resume_content(&rt.library_root, &id, req)?;
    let tpl = get_template(&rt.skill_dir, &meta.template_id)?;
    let paper = PaperSize::parse(&meta.paper)?;
    let logos = known_logo_ids(&rt.skill_dir)?;
    let lint = lint_markdown(&source_for_lint, &tpl, meta.font_size, paper, &logos);
    Ok(SaveResponse {
        meta,
        snapshot,
        lint,
    })
}

#[tauri::command]
fn delete_library_resume(state: State<'_, AppState>, id: String) -> Result<Vec<ResumeMeta>, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    delete_resume(&rt.library_root, &id)?;
    list_resumes(&rt.library_root)
}

#[tauri::command]
fn create_resume_snapshot(
    state: State<'_, AppState>,
    id: String,
    label: String,
) -> Result<SnapshotMeta, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    create_snapshot(&rt.library_root, &id, &label, "manual")
}

#[tauri::command]
fn diff_library_versions(
    state: State<'_, AppState>,
    id: String,
    from_ref: String,
    to_ref: String,
) -> Result<DiffResult, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    diff_resume_versions(&rt.library_root, &id, &from_ref, &to_ref)
}

#[tauri::command]
fn diff_two_library_resumes(
    state: State<'_, AppState>,
    left_id: String,
    right_id: String,
) -> Result<DiffResult, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    diff_two_resumes(&rt.library_root, &left_id, &right_id)
}

#[tauri::command]
fn tailor_library_resume(
    state: State<'_, AppState>,
    req: TailorResumeRequest,
) -> Result<ResumeDetail, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    tailor_resume_from_base(&rt.library_root, &rt.skill_dir, req)
}

#[tauri::command]
fn restore_resume_snapshot(
    state: State<'_, AppState>,
    id: String,
    snapshot_id: String,
) -> Result<ResumeDetail, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    restore_snapshot(&rt.library_root, &id, &snapshot_id)
}

#[tauri::command]
fn lint_resume_source(
    state: State<'_, AppState>,
    source: String,
    template_id: String,
    font_size: f64,
    paper: String,
) -> Result<LintReport, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let tpl = get_template(&rt.skill_dir, &template_id)?;
    let p = PaperSize::parse(&paper)?;
    let logos = known_logo_ids(&rt.skill_dir)?;
    Ok(lint_markdown(&source, &tpl, font_size, p, &logos))
}

#[tauri::command]
async fn compile_library_resume(
    state: State<'_, AppState>,
    id: String,
) -> Result<BuildResponse, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Fast offline cache attempt first, then online fallback
        let outcome = match build_library_resume(
            &rt.library_root,
            &rt.skill_dir,
            &rt.tool_workspace,
            &id,
            rt.preferences.engine_choice(),
            true,
        ) {
            Ok(ok) => ok,
            Err(_) => build_library_resume(
                &rt.library_root,
                &rt.skill_dir,
                &rt.tool_workspace,
                &id,
                rt.preferences.engine_choice(),
                false,
            )?,
        };
        let mut preview_data_urls = Vec::new();
        for p in &outcome.previews {
            preview_data_urls.push(encode_file_as_data_url(p)?);
        }
        let detail = get_resume(&rt.library_root, &id)?;
        Ok(BuildResponse {
            ok: outcome.report.passed,
            report: outcome.report,
            preview_data_urls,
            pdf_path: outcome.pdf_path.to_string_lossy().to_string(),
            tex_path: outcome.tex_path.to_string_lossy().to_string(),
            meta: detail.meta,
        })
    })
    .await
    .map_err(|e| format!("Build task failed: {e}"))?
}

#[tauri::command]
fn set_library_resume_avatar(
    state: State<'_, AppState>,
    id: String,
    source_path: String,
) -> Result<ResumeMeta, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    set_resume_avatar(&rt.library_root, &id, Path::new(&source_path))
}

#[tauri::command]
fn export_resume_pdf(
    state: State<'_, AppState>,
    id: String,
    dest_path: String,
) -> Result<String, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let detail = get_resume(&rt.library_root, &id)?;
    let pdf = detail
        .pdf_path
        .ok_or("No compiled PDF available yet; build the resume first")?;
    fs::copy(&pdf, &dest_path).map_err(|e| format!("Failed exporting PDF to {dest_path}: {e}"))?;
    Ok(dest_path)
}

#[tauri::command]
fn export_library_bundle(
    state: State<'_, AppState>,
    id: String,
    dest_zip: String,
) -> Result<String, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let out = export_resume_bundle(&rt.library_root, &id, Path::new(&dest_zip))?;
    Ok(out.to_string_lossy().to_string())
}

fn write_export_atomic(dest_path: &str, bytes: &[u8]) -> Result<String, String> {
    let trimmed = dest_path.trim();
    if trimmed.is_empty() {
        return Err("Export destination path cannot be empty".to_string());
    }
    let dest = PathBuf::from(trimmed);
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating export directory {}: {e}", parent.display()))?;
    }
    let file_name = dest
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("Invalid export filename: {trimmed}"))?;
    let tmp = dest.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    fs::write(&tmp, bytes)
        .map_err(|e| format!("Failed writing temporary export file {}: {e}", tmp.display()))?;
    #[cfg(windows)]
    if dest.exists() {
        let _ = fs::remove_file(&dest);
    }
    if let Err(err) = fs::rename(&tmp, &dest) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Failed moving export file to {trimmed}: {err}"));
    }
    Ok(trimmed.to_string())
}

#[tauri::command]
fn preview_redacted_resume(source: String, options: RedactionOptions) -> RedactionReport {
    redact_resume_markdown(&source, &options)
}

#[tauri::command]
fn export_redacted_markdown(content: String, dest_path: String) -> Result<String, String> {
    write_export_atomic(&dest_path, content.as_bytes())
}

#[tauri::command]
fn render_resume_ats_text(source: String) -> String {
    export_ats_text(&source)
}

#[tauri::command]
fn export_resume_ats_text(
    state: State<'_, AppState>,
    id: String,
    dest_path: String,
) -> Result<String, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let detail = get_resume(&rt.library_root, &id)?;
    let txt = export_ats_text(&detail.source);
    write_export_atomic(&dest_path, txt.as_bytes())
}

#[tauri::command]
fn export_resume_html(
    state: State<'_, AppState>,
    id: String,
    dest_path: String,
) -> Result<String, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let detail = get_resume(&rt.library_root, &id)?;
    let spec = get_template(&rt.skill_dir, &detail.meta.template_id)?;
    let paper = PaperSize::parse(&detail.meta.paper).unwrap_or(PaperSize::A4);
    let html = export_standalone_html(&detail.source, &spec, paper);
    write_export_atomic(&dest_path, html.as_bytes())
}

#[tauri::command]
fn export_resume_tex(
    state: State<'_, AppState>,
    id: String,
    dest_path: String,
) -> Result<String, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let detail = get_resume(&rt.library_root, &id)?;
    let spec = get_template(&rt.skill_dir, &detail.meta.template_id)?;
    let paper = PaperSize::parse(&detail.meta.paper).unwrap_or(PaperSize::A4);
    let known_logos = known_logo_ids(&rt.skill_dir)?;
    let converted = convert_markdown(
        &detail.source,
        &spec,
        detail.meta.font_size,
        paper,
        detail.meta.avatar.as_deref(),
        &known_logos,
    )?;
    write_export_atomic(&dest_path, converted.tex.as_bytes())
}

#[tauri::command]
fn list_library_docs(state: State<'_, AppState>) -> Result<Vec<LibraryDoc>, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    list_docs(&rt.library_root)
}

#[tauri::command]
fn import_library_doc(
    state: State<'_, AppState>,
    file_path: String,
    title: Option<String>,
    category: String,
    notes: String,
    tags: Vec<String>,
) -> Result<LibraryDoc, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    import_doc_file(
        &rt.library_root,
        Path::new(&file_path),
        title.as_deref(),
        &category,
        &notes,
        &tags,
    )
}

#[tauri::command]
fn import_library_doc_base64(
    state: State<'_, AppState>,
    filename: String,
    base64_data: String,
    title: Option<String>,
    category: String,
    notes: String,
    tags: Vec<String>,
) -> Result<LibraryDoc, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64_data.as_bytes())
        .map_err(|e| format!("Invalid base64 payload: {e}"))?;
    import_doc_bytes(
        &rt.library_root,
        &filename,
        &bytes,
        title.as_deref(),
        &category,
        &notes,
        &tags,
    )
}

#[tauri::command]
async fn get_library_doc_preview(
    state: State<'_, AppState>,
    doc_id: String,
) -> Result<DocPreview, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut prev = read_doc_preview(&rt.library_root, &doc_id)?;
        let mut urls = Vec::new();
        for img_path in &prev.preview_images {
            urls.push(encode_file_as_data_url(Path::new(img_path))?);
        }
        prev.preview_images = urls;
        Ok(prev)
    })
    .await
    .map_err(|e| format!("Doc preview failed: {e}"))?
}

#[tauri::command]
fn update_library_doc_meta(
    state: State<'_, AppState>,
    doc_id: String,
    patch: UpdateDocMetaRequest,
) -> Result<LibraryDoc, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    update_doc_meta(&rt.library_root, &doc_id, patch)
}

#[tauri::command]
fn delete_library_doc(
    state: State<'_, AppState>,
    doc_id: String,
) -> Result<Vec<LibraryDoc>, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    delete_doc(&rt.library_root, &doc_id)?;
    list_docs(&rt.library_root)
}

#[tauri::command]
fn install_custom_logo(
    state: State<'_, AppState>,
    file_path: String,
    id: Option<String>,
) -> Result<Vec<LogoApiItem>, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let _ = add_custom_logo(&rt.skill_dir, Path::new(&file_path), id.as_deref())?;
    load_logo_api_items(&rt.skill_dir)
}

#[tauri::command]
fn read_asset_data_url(state: State<'_, AppState>, path: String) -> Result<String, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    let target = PathBuf::from(&path);
    let assets_dir = rt.skill_dir.join("assets");
    let resolved = if target.is_absolute() {
        target
    } else {
        assets_dir.join(&path)
    };
    if !is_allowed_preview_path(&resolved, &[&rt.library_root, &assets_dir]) {
        return Err("Access denied: path outside library or skill assets".to_string());
    }
    encode_file_as_data_url(&resolved)
}

#[tauri::command]
fn open_library_directory(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    fs::create_dir_all(&rt.library_root)
        .map_err(|e| format!("Failed ensuring library directory: {e}"))?;
    app.opener()
        .open_path(rt.library_root.to_string_lossy().as_ref(), None::<&str>)
        .map_err(|e| format!("Failed opening library directory: {e}"))
}

#[tauri::command]
fn import_library_resume(
    state: State<'_, AppState>,
    req: ImportResumeRequest,
) -> Result<ImportResumeResult, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    import_resume_into_library(&rt.library_root, &rt.skill_dir, req)
}

#[tauri::command]
fn analyze_resume_ats(source: String, jd: String, top_k: Option<usize>) -> AtsMatchReport {
    analyze_ats_match(&source, &jd, top_k)
}

#[tauri::command]
fn audit_resume_evidence(source: String, evidence: String) -> EvidenceAuditReport {
    audit_evidence_claims(&source, &evidence)
}

#[tauri::command]
fn get_template_thumbnail(
    state: State<'_, AppState>,
    filename: String,
) -> Result<String, String> {
    let rt = state.runtime.lock().map_err(|_| "State poisoned")?.clone();
    if filename.contains('/') || filename.contains('\\') || filename.contains("..") {
        return Err("Invalid thumbnail filename".to_string());
    }
    let thumb = rt
        .skill_dir
        .join("assets/templates/thumbnails")
        .join(&filename);
    encode_file_as_data_url(&thumb)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let rt = init_runtime(app.handle())?;
            app.manage(AppState {
                runtime: Mutex::new(rt),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap_app,
            run_environment_setup,
            set_library_directory,
            update_desktop_preferences,
            export_full_library_backup,
            restore_full_library_backup,
            open_library_directory,
            list_library_resumes,
            open_library_resume,
            create_library_resume,
            import_library_resume,
            duplicate_library_resume,
            update_library_resume_meta,
            save_library_resume,
            delete_library_resume,
            create_resume_snapshot,
            diff_library_versions,
            diff_two_library_resumes,
            tailor_library_resume,
            restore_resume_snapshot,
            lint_resume_source,
            analyze_resume_ats,
            audit_resume_evidence,
            compile_library_resume,
            set_library_resume_avatar,
            export_resume_pdf,
            export_library_bundle,
            preview_redacted_resume,
            export_redacted_markdown,
            render_resume_ats_text,
            export_resume_ats_text,
            export_resume_html,
            export_resume_tex,
            list_library_docs,
            import_library_doc,
            import_library_doc_base64,
            get_library_doc_preview,
            update_library_doc_meta,
            delete_library_doc,
            install_custom_logo,
            read_asset_data_url,
            get_template_thumbnail,
        ])
        .run(tauri::generate_context!())
        .expect("error while running LaTeX Resume Studio");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_path_sandbox_rejects_outside_roots() {
        let dir = std::env::temp_dir().join(format!("lrs-desktop-test-{}", std::process::id()));
        let inside = dir.join("inside");
        let outside = dir.join("outside");
        fs::create_dir_all(&inside).unwrap();
        fs::create_dir_all(&outside).unwrap();
        let ok_file = inside.join("a.png");
        let bad_file = outside.join("secret.png");
        fs::write(&ok_file, b"x").unwrap();
        fs::write(&bad_file, b"x").unwrap();

        assert!(is_allowed_preview_path(&ok_file, &[&inside]));
        assert!(!is_allowed_preview_path(&bad_file, &[&inside]));
        assert!(!is_allowed_preview_path(
            &inside.join("../outside/secret.png"),
            &[&inside]
        ));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preferences_validation_rejects_invalid_theme_and_clamps_debounce() {
        let ok = DesktopPreferences {
            theme: "DARK".to_string(),
            auto_save_ms: 50,
            default_paper: "LETTER".to_string(),
            default_engine: "tectonic".to_string(),
        }
        .validated()
        .unwrap();
        assert_eq!(ok.theme, "dark");
        assert_eq!(ok.auto_save_ms, 300);
        assert_eq!(ok.default_paper, "letter");

        let bad = DesktopPreferences {
            theme: "neon".to_string(),
            ..Default::default()
        };
        assert!(bad.validated().is_err());
    }

    #[test]
    fn write_export_atomic_creates_parents_overwrites_cleanly_and_rejects_empty() {
        assert!(write_export_atomic("   ", b"hi").is_err());
        let dir = std::env::temp_dir().join(format!("lrs-export-atomic-{}", std::process::id()));
        let nested = dir.join("sub/resume.html");
        let path_str = nested.to_string_lossy().to_string();
        write_export_atomic(&path_str, b"v1").unwrap();
        assert_eq!(fs::read_to_string(&nested).unwrap(), "v1");
        write_export_atomic(&path_str, b"v2-updated").unwrap();
        assert_eq!(fs::read_to_string(&nested).unwrap(), "v2-updated");
        let _ = fs::remove_dir_all(&dir);
    }
}
