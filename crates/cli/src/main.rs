use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use latex_resume::ats::analyze_ats_match;
use latex_resume::backup::{
    ConflictStrategy, export_library_backup, restore_library_backup, verify_library_backup,
};
use latex_resume::build::{
    BuildOptions, DEFAULT_BUILD_TIMEOUT_SECS, DEFAULT_PREVIEW_DPI, DEFAULT_TECTONIC_BUNDLE,
    EngineChoice, build_resume,
};
use latex_resume::evidence::audit_evidence_claims;
use latex_resume::export::{ExportFormat, export_ats_text, export_standalone_html};
use latex_resume::import::{ImportResumeRequest, import_resume_into_library};
use latex_resume::init::init_workspace;
use latex_resume::library::{
    CreateResumeRequest, TailorResumeRequest, check_library_health, create_resume, create_snapshot,
    delete_doc, diff_resume_versions, diff_two_resumes, duplicate_resume, ensure_library,
    export_resume_bundle, import_doc_file, list_docs, list_resumes, list_snapshots,
    restore_snapshot, tailor_resume_from_base,
};
use latex_resume::logos::{add_custom_logo, known_logo_ids, load_catalogue};
use latex_resume::markdown::{convert_markdown, lint_markdown};
use latex_resume::preview::run_preview_server;
use latex_resume::redact::{RedactionOptions, redact_resume_markdown};
use latex_resume::setup::{diagnose, ensure_engine, ensure_fonts, fetch_school_logos};
use latex_resume::skill::resolve_skill_dir;
use latex_resume::templates::{PaperSize, get_template, load_registry, sync_template_files};
use latex_resume::verify::{render_pdf_thumbnail, render_pdf_to_pngs, verify_pdf};

#[derive(Parser)]
#[command(
    name = "latex-resume",
    version,
    about = "Lightweight pure-Rust core for evidence-based LaTeX resume compilation, verification, rendering, and live preview."
)]
struct Cli {
    /// Path to the latex-resume skill directory (auto-detected if omitted)
    #[arg(long, global = true)]
    skill_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Diagnose environment readiness (engine, fonts, templates, logos) as JSON
    Doctor {
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
    },

    /// Install/verify portable Tectonic engine and prepare static Noto Sans SC fonts in pure Rust
    Setup {
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
        /// Read-only dependency check (alias for doctor)
        #[arg(long)]
        check: bool,
        /// Only prepare fonts
        #[arg(long, hide = true)]
        fonts_only: bool,
    },

    /// Scaffold a private resume workspace with starter Markdown and STAR/XYZ evidence ledger
    Init {
        /// Target workspace directory (recommended under private/)
        #[arg(long)]
        dir: PathBuf,
        /// Starter example language: zh, en, quant-zh, quant
        #[arg(long, default_value = "zh")]
        lang: String,
        /// Initial template ID
        #[arg(long, default_value = "classic")]
        template: String,
        /// Paper size: a4 or letter
        #[arg(long, default_value = "a4")]
        paper: String,
    },

    /// Statically validate resume Markdown syntax, logos, and density before TeX compilation
    Lint {
        #[arg(long)]
        source: PathBuf,
        #[arg(long, default_value = "classic")]
        template: String,
        #[arg(long, default_value_t = 10.5)]
        font_size: f64,
        #[arg(long, default_value = "a4")]
        paper: String,
        /// Optional path to evidence.md for cross-checking numeric claims and placeholders
        #[arg(long)]
        evidence: Option<PathBuf>,
        /// Return exit code 2 when --evidence finds placeholders or unbacked numeric claims
        #[arg(long, requires = "evidence")]
        strict_evidence: bool,
    },

    /// Analyze bilingual JD keyword coverage, quantified impact density, and ATS readiness offline
    Match {
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        jd: Option<PathBuf>,
        #[arg(long, default_value_t = 30)]
        top: usize,
        /// Optional minimum overall score (0-100); returns exit code 2 when below threshold
        #[arg(long)]
        fail_under: Option<u8>,
        #[arg(long)]
        json: bool,
    },

    /// Redact PII (emails, phone numbers, avatar, optional name, custom terms) offline for safe sharing
    Redact {
        #[arg(long)]
        source: PathBuf,
        /// Optional output path for the redacted Markdown (prints to stdout if omitted)
        #[arg(long)]
        output: Option<PathBuf>,
        /// Also replace the header candidate name (# Name) with # [CANDIDATE]
        #[arg(long)]
        mask_name: bool,
        /// Keep ![avatar:...] lines instead of removing them
        #[arg(long)]
        keep_avatar: bool,
        /// Additional sensitive terms to redact (may be passed multiple times)
        #[arg(long)]
        mask: Vec<String>,
        /// Print structured JSON summary (when --output is set) or full report
        #[arg(long)]
        json: bool,
    },

    /// Export resume Markdown to clean ATS plain text (.txt) or self-contained HTML5 (.html)
    Export {
        #[arg(long)]
        source: PathBuf,
        /// Output format: txt (ATS plain text) or html (standalone printable HTML5)
        #[arg(long, default_value = "html")]
        format: String,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, default_value = "classic")]
        template: String,
        #[arg(long, default_value = "a4")]
        paper: String,
    },

    /// Compile Markdown resume into LaTeX, PDF, verification report, and PNG previews
    Build {
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, default_value = "auto")]
        engine: String,
        #[arg(long, default_value_t = 1)]
        pages: usize,
        #[arg(long, default_value_t = 10.5)]
        font_size: f64,
        #[arg(long, default_value = "classic")]
        template: String,
        #[arg(long, default_value = "a4")]
        paper: String,
        #[arg(long)]
        avatar: Option<PathBuf>,
        #[arg(long)]
        only_cached: bool,
        #[arg(long, default_value = DEFAULT_TECTONIC_BUNDLE)]
        bundle: String,
        #[arg(long, default_value_t = DEFAULT_PREVIEW_DPI)]
        dpi: f32,
        #[arg(long, default_value_t = DEFAULT_BUILD_TIMEOUT_SECS)]
        timeout: u64,
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
    },

    /// Verify a compiled PDF against expected text, page count, glyph bounds, and TeX log; render PNGs
    Verify {
        #[arg(long)]
        pdf: PathBuf,
        #[arg(long, conflicts_with = "source")]
        expected: Option<PathBuf>,
        #[arg(long, conflicts_with = "expected")]
        source: Option<PathBuf>,
        #[arg(long, default_value_t = 1)]
        pages: usize,
        #[arg(long)]
        log: Option<PathBuf>,
        #[arg(long)]
        report: Option<PathBuf>,
        #[arg(long)]
        render: Option<PathBuf>,
        #[arg(long, default_value_t = DEFAULT_PREVIEW_DPI)]
        dpi: f32,
        /// Fail if the PDF contains any embedded raster images (used for image-reconstruction verification)
        #[arg(long)]
        forbid_raster_images: bool,
    },

    /// Launch the local visual Tiptap resume editor backed by in-process Rust build & verification
    Preview {
        #[arg(long, default_value = "private/editor")]
        workspace: PathBuf,
        #[arg(long)]
        source: Option<PathBuf>,
        #[arg(long, default_value_t = 1)]
        pages: usize,
        #[arg(long, default_value_t = 8765)]
        port: u16,
        #[arg(long)]
        no_open: bool,
        #[arg(long, default_value = "auto")]
        engine: String,
        #[arg(long, default_value = ".")]
        tool_workspace: PathBuf,
    },

    /// List registered resume templates (text or JSON)
    Templates {
        #[arg(long)]
        json: bool,
        #[arg(long)]
        category: Option<String>,
    },

    /// List bundled, school, local, and custom SVG logos (text or JSON)
    Logos {
        #[arg(long)]
        json: bool,
        #[arg(long)]
        query: Option<String>,
    },

    /// Validate and install a custom SVG logo into assets/logos/custom/
    AddLogo {
        #[arg(long)]
        file: PathBuf,
        #[arg(long)]
        id: Option<String>,
        #[arg(long)]
        name: Option<String>,
    },

    /// Download optional pinned Chinese university SVGs into ignored assets/logos/local/
    FetchSchoolLogos {
        #[arg(long, conflicts_with = "all")]
        school: Option<String>,
        #[arg(long, conflicts_with = "school")]
        all: bool,
    },

    /// Regenerate all assets/templates/*.tex files from assets/templates/registry.json
    SyncTemplates,

    /// Render page 1 of a PDF to a fixed-width PNG thumbnail
    Thumbnail {
        #[arg(long)]
        pdf: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, default_value_t = 320.0)]
        width: f32,
    },

    /// Manage the local file-first Resume Library, version snapshots, and reference documents
    Library {
        /// Library root directory (defaults to private/library)
        #[arg(long, default_value = "private/library")]
        root: PathBuf,
        #[command(subcommand)]
        action: LibraryAction,
    },
}

#[derive(Subcommand)]
enum LibraryAction {
    /// List resumes in the local library
    List {
        #[arg(long)]
        json: bool,
        /// Optional substring filter across title, role, company, template, and tags
        #[arg(long)]
        query: Option<String>,
        /// Optional exact tag filter (case-insensitive)
        #[arg(long)]
        tag: Option<String>,
    },
    /// Create a new resume in the library
    Create {
        #[arg(long)]
        title: String,
        #[arg(long)]
        id: Option<String>,
        #[arg(long, default_value = "")]
        role: String,
        #[arg(long, default_value = "")]
        company: String,
        #[arg(long, default_value = "zh")]
        lang: String,
        #[arg(long, default_value = "classic")]
        template: String,
        #[arg(long, default_value = "a4")]
        paper: String,
        /// Optional tags (may be passed multiple times)
        #[arg(long)]
        tag: Vec<String>,
    },
    /// Duplicate an existing resume
    Duplicate {
        #[arg(long)]
        id: String,
        #[arg(long)]
        title: Option<String>,
    },
    /// Create a manual version snapshot for a resume
    Snapshot {
        #[arg(long)]
        id: String,
        #[arg(long, default_value = "手动快照")]
        label: String,
    },
    /// List version snapshots for a resume
    Snapshots {
        #[arg(long)]
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Show line diff between two versions (snapshot IDs or "current")
    Diff {
        #[arg(long)]
        id: String,
        #[arg(long)]
        from: String,
        #[arg(long, default_value = "current")]
        to: String,
        #[arg(long)]
        json: bool,
    },
    /// Show line diff between two different resumes in the library
    DiffResumes {
        #[arg(long)]
        left: String,
        #[arg(long)]
        right: String,
        #[arg(long)]
        json: bool,
    },
    /// Clone an existing base resume into a tailored role/company variant with optional JD
    Tailor {
        #[arg(long)]
        from: String,
        #[arg(long)]
        title: String,
        #[arg(long, default_value = "")]
        role: String,
        #[arg(long, default_value = "")]
        company: String,
        /// Optional path to a Job Description (.md/.txt) file to seed jd.md
        #[arg(long)]
        jd: Option<PathBuf>,
        /// Optional additional tags (may be passed multiple times)
        #[arg(long)]
        tag: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    /// Restore a resume from a saved snapshot (automatically saves a pre_restore backup)
    Restore {
        #[arg(long)]
        id: String,
        #[arg(long)]
        snapshot: String,
    },
    /// Export a portable ZIP bundle of a library resume and its latest build
    Export {
        #[arg(long)]
        id: String,
        #[arg(long)]
        output: PathBuf,
    },
    /// List imported personal reference & work documents
    Docs {
        #[arg(long)]
        json: bool,
    },
    /// Import a local PDF/PNG/JPG/SVG/MD/TXT document into the library docs hub
    ImportDoc {
        #[arg(long)]
        file: PathBuf,
        #[arg(long)]
        title: Option<String>,
        #[arg(long, default_value = "work-doc")]
        category: String,
        #[arg(long, default_value = "")]
        notes: String,
    },
    /// Delete an imported document from the docs hub
    DeleteDoc {
        #[arg(long)]
        id: String,
    },
    /// Import an existing Markdown file, text-based PDF resume, or legacy workspace directory into the library
    Import {
        #[arg(long)]
        path: PathBuf,
        #[arg(long)]
        title: Option<String>,
        #[arg(long, default_value = "")]
        role: String,
        #[arg(long, default_value = "")]
        company: String,
        #[arg(long)]
        tag: Vec<String>,
        #[arg(long)]
        template: Option<String>,
        #[arg(long)]
        paper: Option<String>,
        /// Skip archiving the original PDF into the Personal Docs Hub
        #[arg(long)]
        no_archive: bool,
        #[arg(long)]
        json: bool,
    },
    /// Export the entire Resume Library & Docs Hub into a SHA-256 verified portable ZIP backup
    Backup {
        #[arg(long)]
        output: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Read-only integrity & SHA-256 verification of a Resume Library backup ZIP
    VerifyBackup {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Verify and non-destructively restore a Resume Library backup ZIP
    RestoreBackup {
        #[arg(long)]
        input: PathBuf,
        /// Conflict policy when a resume ID already exists: skip or rename
        #[arg(long, default_value = "skip")]
        strategy: String,
        #[arg(long)]
        json: bool,
    },
    /// Batch-audit all resumes and docs in the library (lint, evidence, placeholders, SHA-256, links)
    Check {
        /// Also return exit code 2 if any resume has unbacked quantitative claims
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        json: bool,
    },
}

fn run() -> Result<i32, String> {
    let cli = Cli::parse();
    let skill_dir = resolve_skill_dir(cli.skill_dir.as_deref())?;

    match cli.command {
        Commands::Doctor { workspace } => {
            let ws = workspace.canonicalize().unwrap_or(workspace);
            let report = diagnose(&skill_dir, &ws);
            println!("{}", serde_json::to_string_pretty(&report).unwrap());
            Ok(if report.ready { 0 } else { 1 })
        }
        Commands::Setup {
            workspace,
            check,
            fonts_only,
        } => {
            fs::create_dir_all(&workspace)
                .map_err(|e| format!("Failed creating workspace: {e}"))?;
            let ws = workspace
                .canonicalize()
                .map_err(|e| format!("Failed resolving workspace: {e}"))?;
            if check {
                let report = diagnose(&skill_dir, &ws);
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
                return Ok(if report.ready { 0 } else { 1 });
            }
            if fonts_only {
                ensure_fonts(&skill_dir, &ws)?;
                return Ok(0);
            }
            let engine_path = ensure_engine(&skill_dir, &ws)?;
            eprintln!("TeX engine ready: {}", engine_path.display());
            ensure_fonts(&skill_dir, &ws)?;
            println!(
                "Ready. Pure-Rust core active (zero Python/.venv/PyMuPDF). Engine: {}",
                engine_path.display()
            );
            Ok(0)
        }
        Commands::Init {
            dir,
            lang,
            template,
            paper,
        } => {
            let paper = PaperSize::parse(&paper)?;
            let created = init_workspace(&skill_dir, &dir, &lang, &template, paper)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "ok": true,
                    "workspace": dir.to_string_lossy(),
                    "template": template,
                    "paper": paper.name(),
                    "files": created.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>()
                }))
                .unwrap()
            );
            Ok(0)
        }
        Commands::Lint {
            source,
            template,
            font_size,
            paper,
            evidence,
            strict_evidence,
        } => {
            let text = fs::read_to_string(&source)
                .map_err(|e| format!("Failed reading {}: {e}", source.display()))?;
            let tpl = get_template(&skill_dir, &template)?;
            let paper = PaperSize::parse(&paper)?;
            let logos = known_logo_ids(&skill_dir)?;
            let report = lint_markdown(&text, &tpl, font_size, paper, &logos);
            let mut strict_failed = false;
            if let Some(ev_path) = evidence {
                let ev_text = fs::read_to_string(&ev_path)
                    .map_err(|e| format!("Failed reading evidence {}: {e}", ev_path.display()))?;
                let ev_audit = audit_evidence_claims(&text, &ev_text);
                if strict_evidence
                    && (!ev_audit.placeholders.is_empty() || !ev_audit.unbacked_claims.is_empty())
                {
                    strict_failed = true;
                }
                let mut val = serde_json::to_value(&report).unwrap();
                if let Some(obj) = val.as_object_mut() {
                    obj.insert(
                        "evidence_audit".to_string(),
                        serde_json::to_value(&ev_audit).unwrap(),
                    );
                }
                println!("{}", serde_json::to_string_pretty(&val).unwrap());
            } else {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            }
            if !report.valid {
                Ok(1)
            } else if strict_failed {
                Ok(2)
            } else {
                Ok(0)
            }
        }
        Commands::Match {
            source,
            jd,
            top,
            fail_under,
            json,
        } => {
            if let Some(min_score) = fail_under
                && min_score > 100
            {
                return Err("--fail-under must be between 0 and 100".to_string());
            }
            let resume_raw = fs::read_to_string(&source)
                .map_err(|e| format!("Failed reading {}: {e}", source.display()))?;
            let jd_raw = match jd {
                Some(ref p) => fs::read_to_string(p)
                    .map_err(|e| format!("Failed reading JD {}: {e}", p.display()))?,
                None => String::new(),
            };
            let report = analyze_ats_match(&resume_raw, &jd_raw, Some(top));
            if json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!(
                    "ATS Match Score: {}/100  (Keywords: {}/100, {}/{} matched | Quantified bullets: {}/{} [{:.0}%])",
                    report.overall_score,
                    report.keyword_score,
                    report.matched_count,
                    report.total_jd_keywords,
                    report.quantified_bullet_count,
                    report.bullet_count,
                    report.quantified_ratio * 100.0
                );
                if !report.matched_keywords.is_empty() {
                    let matched: Vec<&str> = report
                        .matched_keywords
                        .iter()
                        .take(12)
                        .map(|k| k.term.as_str())
                        .collect();
                    println!("Matched : {}", matched.join(", "));
                }
                if !report.missing_keywords.is_empty() {
                    let missing: Vec<&str> = report
                        .missing_keywords
                        .iter()
                        .take(12)
                        .map(|k| k.term.as_str())
                        .collect();
                    println!("Missing : {}", missing.join(", "));
                }
                for tip in &report.suggestions {
                    println!("Tip     : {tip}");
                }
            }
            if let Some(min_score) = fail_under
                && report.overall_score < min_score
            {
                return Ok(2);
            }
            Ok(0)
        }
        Commands::Redact {
            source,
            output,
            mask_name,
            keep_avatar,
            mask,
            json,
        } => {
            let raw = fs::read_to_string(&source)
                .map_err(|e| format!("Failed reading {}: {e}", source.display()))?;
            let report = redact_resume_markdown(
                &raw,
                &RedactionOptions {
                    mask_name,
                    mask_avatar: !keep_avatar,
                    mask_emails: true,
                    mask_phones: true,
                    custom_terms: mask,
                },
            );
            if let Some(out_path) = output {
                if let Some(parent) = out_path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    fs::create_dir_all(parent).map_err(|e| {
                        format!("Failed creating output directory {}: {e}", parent.display())
                    })?;
                }
                fs::write(&out_path, report.redacted_markdown.as_bytes())
                    .map_err(|e| format!("Failed writing {}: {e}", out_path.display()))?;
                if json {
                    let summary = serde_json::json!({
                        "output": out_path.display().to_string(),
                        "name_redacted": report.name_redacted,
                        "avatar_removed": report.avatar_removed,
                        "emails_redacted": report.emails_redacted,
                        "phones_redacted": report.phones_redacted,
                        "custom_redactions": report.custom_redactions,
                        "total_redactions": report.total_redactions,
                    });
                    println!("{}", serde_json::to_string_pretty(&summary).unwrap());
                } else {
                    println!(
                        "Redacted {} items (emails={}, phones={}, custom={}, name={}, avatar={}) -> {}",
                        report.total_redactions,
                        report.emails_redacted,
                        report.phones_redacted,
                        report.custom_redactions,
                        report.name_redacted,
                        report.avatar_removed,
                        out_path.display()
                    );
                }
            } else if json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                print!("{}", report.redacted_markdown);
            }
            Ok(0)
        }
        Commands::Export {
            source,
            format,
            output,
            template,
            paper,
        } => {
            let fmt = ExportFormat::parse(&format)?;
            let paper_size = PaperSize::parse(&paper)?;
            let raw = fs::read_to_string(&source)
                .map_err(|e| format!("Failed reading {}: {e}", source.display()))?;
            let rendered = match fmt {
                ExportFormat::Txt => export_ats_text(&raw),
                ExportFormat::Html => {
                    let spec = get_template(&skill_dir, &template)?;
                    export_standalone_html(&raw, &spec, paper_size)
                }
            };
            if let Some(parent) = output.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent).map_err(|e| {
                    format!("Failed creating output directory {}: {e}", parent.display())
                })?;
            }
            fs::write(&output, rendered.as_bytes())
                .map_err(|e| format!("Failed writing {}: {e}", output.display()))?;
            println!(
                "Exported {:?} ({} bytes) -> {}",
                fmt,
                rendered.len(),
                output.display()
            );
            Ok(0)
        }
        Commands::Build {
            source,
            output,
            engine,
            pages,
            font_size,
            template,
            paper,
            avatar,
            only_cached,
            bundle,
            dpi,
            timeout,
            workspace,
        } => {
            let ws = workspace.canonicalize().unwrap_or(workspace);
            let opts = BuildOptions {
                skill_dir,
                workspace: ws,
                source,
                output,
                engine: EngineChoice::parse(&engine)?,
                pages,
                font_size,
                template_id: template,
                paper: PaperSize::parse(&paper)?,
                avatar,
                only_cached,
                bundle,
                dpi,
                timeout_secs: timeout,
            };
            let outcome = build_resume(&opts)?;
            println!("{}", serde_json::to_string_pretty(&outcome.report).unwrap());
            Ok(if outcome.report.passed { 0 } else { 1 })
        }
        Commands::Verify {
            pdf,
            expected,
            source,
            pages,
            log,
            report,
            render,
            dpi,
            forbid_raster_images,
        } => {
            let expected_text = if let Some(src_path) = source {
                let raw = fs::read_to_string(&src_path)
                    .map_err(|e| format!("Failed reading source: {e}"))?;
                let tpl = get_template(&skill_dir, "classic")?;
                let logos = known_logo_ids(&skill_dir)?;
                convert_markdown(&raw, &tpl, 10.5, PaperSize::A4, None, &logos)?.expected_text
            } else if let Some(exp_path) = expected {
                fs::read_to_string(&exp_path)
                    .map_err(|e| format!("Failed reading expected text: {e}"))?
            } else {
                return Err("Provide either --expected or --source".to_string());
            };

            let (mut rep, actual) = verify_pdf(&pdf, &expected_text, pages, log.as_deref())?;
            if forbid_raster_images && rep.embedded_raster_images > 0 {
                rep.passed = false;
            }
            if let Some(prefix) = render {
                let pngs = render_pdf_to_pngs(&pdf, &prefix, dpi)?;
                rep.previews = Some(
                    pngs.iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect(),
                );
            }
            let target = report.unwrap_or_else(|| pdf.with_extension("verification.json"));
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating report dir: {e}"))?;
            }
            let json = serde_json::to_string_pretty(&rep).unwrap();
            fs::write(&target, format!("{json}\n"))
                .map_err(|e| format!("Failed writing report: {e}"))?;
            fs::write(target.with_extension("extracted.txt"), &actual)
                .map_err(|e| format!("Failed writing extracted text: {e}"))?;
            println!("{json}");
            Ok(if rep.passed { 0 } else { 1 })
        }
        Commands::Preview {
            workspace,
            source,
            pages,
            port,
            no_open,
            engine,
            tool_workspace,
        } => {
            let tool_ws = tool_workspace.canonicalize().unwrap_or(tool_workspace);
            run_preview_server(
                skill_dir,
                tool_ws,
                &workspace,
                source.as_deref(),
                pages,
                port,
                no_open,
                EngineChoice::parse(&engine)?,
                None,
            )?;
            Ok(0)
        }
        Commands::Templates { json, category } => {
            let mut list = load_registry(&skill_dir)?;
            if let Some(cat) = category {
                let lower = cat.to_ascii_lowercase();
                list.retain(|t| t.category.to_ascii_lowercase() == lower);
            }
            if json {
                let api: Vec<_> = list.iter().map(|t| t.to_api_item()).collect();
                println!("{}", serde_json::to_string_pretty(&api).unwrap());
            } else {
                for t in list {
                    println!(
                        "{:<20} {:<10} [{}] {}",
                        t.id, t.name, t.category_label, t.description
                    );
                }
            }
            Ok(0)
        }
        Commands::Logos { json, query } => {
            let cat = load_catalogue(&skill_dir)?;
            let q = query.map(|s| s.to_ascii_lowercase());
            let items: Vec<_> = cat
                .into_values()
                .filter(|item| match &q {
                    None => true,
                    Some(needle) => {
                        let hay = format!(
                            "{} {} {} {}",
                            item.id,
                            item.name,
                            item.english_name.as_deref().unwrap_or(""),
                            item.aliases.join(" ")
                        )
                        .to_ascii_lowercase();
                        hay.contains(needle)
                    }
                })
                .collect();
            if json {
                println!("{}", serde_json::to_string_pretty(&items).unwrap());
            } else {
                for item in items {
                    println!("{:<20} {:<18} [{}]", item.id, item.name, item.storage);
                }
            }
            Ok(0)
        }
        Commands::AddLogo { file, id, name: _ } => {
            let (slug, dest) = add_custom_logo(&skill_dir, &file, id.as_deref())?;
            println!("Successfully installed custom logo: {slug} -> {}", dest.display());
            println!("You can now use ![logo:{slug}] in your resume Markdown.");
            Ok(0)
        }
        Commands::FetchSchoolLogos { school, all } => {
            let (ok, failed) = fetch_school_logos(&skill_dir, school.as_deref(), all)?;
            println!("{ok} local schools downloaded; {failed} rejected or failed.");
            Ok(0)
        }
        Commands::SyncTemplates => {
            let count = sync_template_files(&skill_dir)?;
            println!("Synced {count} LaTeX template files from registry.json.");
            Ok(0)
        }
        Commands::Thumbnail { pdf, output, width } => {
            render_pdf_thumbnail(&pdf, &output, width)?;
            println!("Rendered thumbnail: {}", output.display());
            Ok(0)
        }
        Commands::Library { root, action } => {
            ensure_library(&root, &skill_dir)?;
            match action {
                LibraryAction::List { json, query, tag } => {
                    let mut items = list_resumes(&root)?;
                    if let Some(q) = query.as_deref().map(|s| s.trim().to_ascii_lowercase())
                        && !q.is_empty()
                    {
                        items.retain(|r| {
                            format!(
                                "{} {} {} {} {}",
                                r.title,
                                r.target_role,
                                r.company,
                                r.template_id,
                                r.tags.join(" ")
                            )
                            .to_ascii_lowercase()
                            .contains(&q)
                        });
                    }
                    if let Some(t) = tag.as_deref().map(|s| s.trim().to_ascii_lowercase())
                        && !t.is_empty()
                    {
                        items.retain(|r| r.tags.iter().any(|x| x.to_ascii_lowercase() == t));
                    }
                    if json {
                        println!("{}", serde_json::to_string_pretty(&items).unwrap());
                    } else {
                        for r in items {
                            println!(
                                "{:<24} {:<18} [{:<16} {:<6}] snaps={} {}",
                                r.id, r.title, r.template_id, r.paper, r.snapshot_count, r.updated_at
                            );
                        }
                    }
                    Ok(0)
                }
                LibraryAction::Create {
                    title,
                    id,
                    role,
                    company,
                    lang,
                    template,
                    paper,
                    tag,
                } => {
                    let detail = create_resume(
                        &root,
                        &skill_dir,
                        CreateResumeRequest {
                            title,
                            id,
                            target_role: role,
                            company,
                            tags: tag,
                            lang,
                            template_id: template,
                            paper,
                            font_size: 10.5,
                            pages: 1,
                            initial_source: None,
                            initial_jd: None,
                        },
                    )?;
                    println!("{}", serde_json::to_string_pretty(&detail.meta).unwrap());
                    Ok(0)
                }
                LibraryAction::Duplicate { id, title } => {
                    let detail = duplicate_resume(&root, &id, title.as_deref())?;
                    println!("{}", serde_json::to_string_pretty(&detail.meta).unwrap());
                    Ok(0)
                }
                LibraryAction::Snapshot { id, label } => {
                    let snap = create_snapshot(&root, &id, &label, "manual")?;
                    println!("{}", serde_json::to_string_pretty(&snap).unwrap());
                    Ok(0)
                }
                LibraryAction::Snapshots { id, json } => {
                    let snaps = list_snapshots(&root, &id)?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&snaps).unwrap());
                    } else {
                        for s in snaps {
                            println!(
                                "{:<26} [{:<11}] {:<20} {} ({} chars)",
                                s.id, s.trigger, s.created_at, s.label, s.char_count
                            );
                        }
                    }
                    Ok(0)
                }
                LibraryAction::Diff { id, from, to, json } => {
                    let diff = diff_resume_versions(&root, &id, &from, &to)?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&diff).unwrap());
                    } else {
                        println!(
                            "--- {}\n+++ {} (+{} / -{})",
                            diff.from_label, diff.to_label, diff.insertions, diff.deletions
                        );
                        for line in &diff.lines {
                            let prefix = match line.kind.as_str() {
                                "insert" => '+',
                                "delete" => '-',
                                _ => ' ',
                            };
                            println!("{prefix}{}", line.text);
                        }
                    }
                    Ok(0)
                }
                LibraryAction::DiffResumes { left, right, json } => {
                    let diff = diff_two_resumes(&root, &left, &right)?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&diff).unwrap());
                    } else {
                        println!(
                            "--- {}\n+++ {} (+{} / -{})",
                            diff.from_label, diff.to_label, diff.insertions, diff.deletions
                        );
                        for line in &diff.lines {
                            let prefix = match line.kind.as_str() {
                                "insert" => '+',
                                "delete" => '-',
                                _ => ' ',
                            };
                            println!("{prefix}{}", line.text);
                        }
                    }
                    Ok(0)
                }
                LibraryAction::Tailor {
                    from,
                    title,
                    role,
                    company,
                    jd,
                    tag,
                    json,
                } => {
                    let jd_text = match jd {
                        Some(path) => fs::read_to_string(&path).map_err(|e| {
                            format!("failed to read JD file {}: {e}", path.display())
                        })?,
                        None => String::new(),
                    };
                    let detail = tailor_resume_from_base(
                        &root,
                        &skill_dir,
                        TailorResumeRequest {
                            source_id: from,
                            title,
                            target_role: role,
                            company,
                            tags: tag,
                            jd: jd_text,
                        },
                    )?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&detail.meta).unwrap());
                    } else {
                        println!(
                            "Tailored resume -> id={} title=\"{}\" (role={}, company={}, template={})",
                            detail.meta.id,
                            detail.meta.title,
                            detail.meta.target_role,
                            detail.meta.company,
                            detail.meta.template_id
                        );
                    }
                    Ok(0)
                }
                LibraryAction::Restore { id, snapshot } => {
                    let detail = restore_snapshot(&root, &id, &snapshot)?;
                    println!("{}", serde_json::to_string_pretty(&detail.meta).unwrap());
                    Ok(0)
                }
                LibraryAction::Export { id, output } => {
                    let out = export_resume_bundle(&root, &id, &output)?;
                    println!("Exported bundle: {}", out.display());
                    Ok(0)
                }
                LibraryAction::Docs { json } => {
                    let docs = list_docs(&root)?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&docs).unwrap());
                    } else {
                        for d in docs {
                            println!(
                                "{:<24} [{:<15}] {:<8} {} ({} B)",
                                d.id, d.category, d.kind, d.title, d.bytes
                            );
                        }
                    }
                    Ok(0)
                }
                LibraryAction::ImportDoc {
                    file,
                    title,
                    category,
                    notes,
                } => {
                    let doc =
                        import_doc_file(&root, &file, title.as_deref(), &category, &notes, &[])?;
                    println!("{}", serde_json::to_string_pretty(&doc).unwrap());
                    Ok(0)
                }
                LibraryAction::DeleteDoc { id } => {
                    delete_doc(&root, &id)?;
                    println!("Deleted document: {id}");
                    Ok(0)
                }
                LibraryAction::Import {
                    path,
                    title,
                    role,
                    company,
                    tag,
                    template,
                    paper,
                    no_archive,
                    json,
                } => {
                    let result = import_resume_into_library(
                        &root,
                        &skill_dir,
                        ImportResumeRequest {
                            source_path: path,
                            title,
                            target_role: role,
                            company,
                            tags: tag,
                            template_id: template,
                            paper,
                            archive_original: !no_archive,
                        },
                    )?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&result).unwrap());
                    } else {
                        println!(
                            "Imported [{}] -> id={} title=\"{}\" (template={}, paper={})",
                            result.source_kind,
                            result.resume.meta.id,
                            result.resume.meta.title,
                            result.resume.meta.template_id,
                            result.resume.meta.paper
                        );
                        if let Some(ref doc_id) = result.archived_doc_id {
                            println!("Archived original PDF in Docs Hub: {doc_id}");
                        }
                        for w in &result.warnings {
                            println!("Note: {w}");
                        }
                    }
                    Ok(0)
                }
                LibraryAction::Backup { output, json } => {
                    let report = export_library_backup(&root, &output)?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        println!(
                            "Backed up {} resumes + {} docs ({} files, {} B) -> {} (SHA-256: {})",
                            report.resume_count,
                            report.doc_count,
                            report.total_files,
                            report.total_bytes,
                            report.output_path,
                            &report.archive_sha256[..16]
                        );
                    }
                    Ok(0)
                }
                LibraryAction::VerifyBackup { input, json } => {
                    let manifest = verify_library_backup(&input)?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&manifest).unwrap());
                    } else {
                        println!(
                            "Backup OK (schema v{}, app v{}, {} resumes, {} docs, {} verified files, created {})",
                            manifest.schema_version,
                            manifest.app_version,
                            manifest.resume_ids.len(),
                            manifest.doc_ids.len(),
                            manifest.files.len(),
                            manifest.created_at
                        );
                    }
                    Ok(0)
                }
                LibraryAction::RestoreBackup {
                    input,
                    strategy,
                    json,
                } => {
                    let policy = ConflictStrategy::parse(&strategy)?;
                    let report = restore_library_backup(&root, &skill_dir, &input, policy)?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        println!(
                            "Verified {} files | restored={} renamed={} skipped={} | docs restored={} skipped={}",
                            report.verified_files,
                            report.restored_resumes.len(),
                            report.renamed_resumes.len(),
                            report.skipped_resumes.len(),
                            report.restored_docs,
                            report.skipped_docs
                        );
                    }
                    Ok(0)
                }
                LibraryAction::Check { strict, json } => {
                    let report = check_library_health(&root, &skill_dir)?;
                    if json {
                        println!("{}", serde_json::to_string_pretty(&report).unwrap());
                    } else {
                        println!(
                            "Library Health: {} | resumes {}/{} OK | docs {}/{} OK | issues={} | unbacked_claims={}",
                            if report.healthy { "HEALTHY" } else { "ISSUES FOUND" },
                            report.healthy_resumes,
                            report.total_resumes,
                            report.healthy_docs,
                            report.total_docs,
                            report.total_issues,
                            report.total_unbacked_claims
                        );
                        for r in &report.resumes {
                            if !r.issues.is_empty() || (strict && r.unbacked_claim_count > 0) {
                                println!(
                                    "  [resume:{}] {} (issues={}, unbacked={})",
                                    r.id,
                                    r.title,
                                    r.issues.len(),
                                    r.unbacked_claim_count
                                );
                                for msg in &r.issues {
                                    println!("    - {msg}");
                                }
                            }
                        }
                        for d in &report.docs {
                            if !d.issues.is_empty() {
                                println!("  [doc:{}] {}", d.id, d.title);
                                for msg in &d.issues {
                                    println!("    - {msg}");
                                }
                            }
                        }
                    }
                    let strict_fail = strict && report.total_unbacked_claims > 0;
                    if !report.healthy || strict_fail {
                        Ok(2)
                    } else {
                        Ok(0)
                    }
                }
            }
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code as u8),
        Err(msg) => {
            eprintln!("Error: {msg}");
            ExitCode::from(1)
        }
    }
}
