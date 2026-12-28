import { invoke } from '@tauri-apps/api/core';

export interface DoctorReport {
  ready: boolean;
  runtime: string;
  version: string;
  skill_dir: string;
  workspace: string;
  engine: string | null;
  engine_path: string | null;
  fonts_ready: boolean;
  templates_count: number;
  logos_count: number;
  missing: string[];
}

export interface TemplateApiItem {
  id: string;
  name: string;
  english_name: string;
  category: string;
  category_label: string;
  description: string;
  thumbnail: string;
  thumbnails: Record<string, string>;
  layout: {
    columns: number;
    header_align: string;
    section_style: string;
    accent_color: string;
    body_color: string;
    muted_color: string;
    link_color: string;
    english_font: string;
    name_size: number;
    section_size: number;
    margins: { top: number; bottom: number; left: number; right: number };
  };
}

export interface LogoApiItem {
  id: string;
  name: string;
  english_name: string | null;
  aliases: string[];
  category: string;
  storage: string;
  file: string;
  custom: boolean;
  aspect_ratio: number;
  data_url: string;
}

export interface ResumeMeta {
  id: string;
  title: string;
  target_role: string;
  company: string;
  tags: string[];
  lang: string;
  template_id: string;
  paper: string;
  font_size: number;
  pages: number;
  avatar: string | null;
  created_at: string;
  updated_at: string;
  snapshot_count: number;
  last_build_passed: boolean | null;
  last_build_at: string | null;
}

export interface SnapshotMeta {
  id: string;
  created_at: string;
  label: string;
  trigger: string;
  template_id: string;
  paper: string;
  font_size: number;
  pages: number;
  content_sha256: string;
  char_count: number;
  line_count: number;
}

export interface VerificationReport {
  exact_text_match: boolean;
  expected_characters: number;
  actual_characters: number;
  differences: Array<{ kind: string; expected: string; actual: string }>;
  pdf_sha256: string;
  page_count: number;
  expected_pages: number;
  out_of_page_glyphs: Array<{ page: number; text: string }>;
  font_and_overflow_warnings: string[];
  log_checked: boolean;
  embedded_raster_images: number;
  passed: boolean;
}

export interface ResumeDetail {
  meta: ResumeMeta;
  source: string;
  evidence: string;
  jd: string;
  snapshots: SnapshotMeta[];
  latest_verification: VerificationReport | null;
  preview_files: string[];
  pdf_path: string | null;
  tex_path: string | null;
}

export interface LintReport {
  valid: boolean;
  errors: Array<{ line: number | null; code: string; message: string }>;
  warnings: Array<{ line: number | null; code: string; message: string }>;
  stats: {
    sections: number;
    entries: number;
    bullets: number;
    characters: number;
    logos: number;
    has_avatar: boolean;
  };
}

export interface LibraryDoc {
  id: string;
  title: string;
  category: string;
  filename: string;
  original_name: string;
  kind: string;
  bytes: number;
  sha256: string;
  tags: string[];
  notes: string;
  linked_resume_ids: string[];
  created_at: string;
  updated_at: string;
}

export interface DocPreview {
  doc: LibraryDoc;
  file_path: string;
  text_content: string | null;
  preview_images: string[];
  page_count: number | null;
}

export interface DiffResult {
  from_ref: string;
  to_ref: string;
  from_label: string;
  to_label: string;
  insertions: number;
  deletions: number;
  lines: Array<{
    kind: 'equal' | 'insert' | 'delete';
    old_line: number | null;
    new_line: number | null;
    text: string;
  }>;
}

export interface DesktopPreferences {
  theme: 'system' | 'light' | 'dark';
  auto_save_ms: number;
  default_paper: 'a4' | 'letter';
  default_engine: 'auto' | 'tectonic' | 'xelatex';
}

export interface BackupExportReport {
  output_path: string;
  total_files: number;
  total_bytes: number;
  resume_count: number;
  doc_count: number;
  archive_sha256: string;
}

export interface BackupRestoreReport {
  restored_resumes: string[];
  renamed_resumes: Array<[string, string]>;
  skipped_resumes: string[];
  restored_docs: number;
  skipped_docs: number;
  verified_files: number;
}

export interface BootstrapPayload {
  version: string;
  library_root: string;
  skill_dir: string;
  preferences: DesktopPreferences;
  doctor: DoctorReport;
  templates: TemplateApiItem[];
  logos: LogoApiItem[];
  resumes: ResumeMeta[];
  active_resume_id: string | null;
  active_resume: ResumeDetail | null;
  docs: LibraryDoc[];
}

export interface BuildResponse {
  ok: boolean;
  report: VerificationReport;
  preview_data_urls: string[];
  pdf_path: string;
  tex_path: string;
  meta: ResumeMeta;
}

export interface SaveResponse {
  meta: ResumeMeta;
  snapshot: SnapshotMeta | null;
  lint: LintReport;
}

export interface KeywordHit {
  term: string;
  canonical: string;
  jd_count: number;
  resume_count: number;
  weight: number;
}

export interface AtsMatchReport {
  jd_provided: boolean;
  overall_score: number;
  keyword_score: number;
  quantified_ratio: number;
  total_jd_keywords: number;
  matched_count: number;
  missing_count: number;
  bullet_count: number;
  quantified_bullet_count: number;
  section_count: number;
  section_titles: string[];
  char_count: number;
  matched_keywords: KeywordHit[];
  missing_keywords: KeywordHit[];
  suggestions: string[];
}

export interface ImportResumeRequest {
  source_path: string;
  title?: string | null;
  target_role?: string;
  company?: string;
  tags?: string[];
  template_id?: string | null;
  paper?: string | null;
  archive_original?: boolean;
}

export interface ImportResumeResult {
  resume: ResumeDetail;
  source_kind: string;
  archived_doc_id: string | null;
  warnings: string[];
}

export interface MetricClaim {
  line: number;
  metric: string;
  number_key: string;
  context: string;
}

export interface PlaceholderHit {
  line: number;
  marker: string;
  context: string;
}

export interface TailorResumeRequest {
  source_id: string;
  title: string;
  target_role?: string;
  company?: string;
  tags?: string[];
  jd?: string;
}

export interface EvidenceAuditReport {
  evidence_provided: boolean;
  total_claims: number;
  backed_claims: number;
  coverage_ratio: number;
  backed_list: MetricClaim[];
  unbacked_claims: MetricClaim[];
  placeholders: PlaceholderHit[];
}

export interface RedactionOptions {
  mask_name: boolean;
  mask_avatar: boolean;
  mask_emails: boolean;
  mask_phones: boolean;
  custom_terms: string[];
}

export interface RedactionReport {
  redacted_markdown: string;
  name_redacted: boolean;
  avatar_removed: boolean;
  emails_redacted: number;
  phones_redacted: number;
  custom_redactions: number;
  total_redactions: number;
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export const desktopApi = {
  bootstrap: () => invoke<BootstrapPayload>('bootstrap_app'),
  runSetup: () => invoke<DoctorReport>('run_environment_setup'),
  setLibraryDir: (newDir: string) => invoke<BootstrapPayload>('set_library_directory', { newDir }),
  updatePreferences: (preferences: DesktopPreferences) =>
    invoke<DesktopPreferences>('update_desktop_preferences', { preferences }),
  exportFullBackup: (destZip: string) =>
    invoke<BackupExportReport>('export_full_library_backup', { destZip }),
  restoreFullBackup: (zipPath: string, strategy: 'skip' | 'rename') =>
    invoke<BackupRestoreReport>('restore_full_library_backup', { zipPath, strategy }),
  openLibraryDir: () => invoke<void>('open_library_directory'),
  listResumes: () => invoke<ResumeMeta[]>('list_library_resumes'),
  openResume: (id: string) => invoke<ResumeDetail>('open_library_resume', { id }),
  createResume: (req: {
    title: string;
    target_role?: string;
    company?: string;
    tags?: string[];
    lang?: string;
    template_id?: string;
    paper?: string;
    font_size?: number;
    pages?: number;
  }) =>
    invoke<ResumeDetail>('create_library_resume', {
      req: {
        title: req.title,
        target_role: req.target_role ?? '',
        company: req.company ?? '',
        tags: req.tags ?? [],
        lang: req.lang ?? 'zh',
        template_id: req.template_id ?? 'classic',
        paper: req.paper ?? 'a4',
        font_size: req.font_size ?? 10.5,
        pages: req.pages ?? 1,
      },
    }),
  duplicateResume: (id: string, newTitle?: string) =>
    invoke<ResumeDetail>('duplicate_library_resume', { id, newTitle: newTitle ?? null }),
  importResume: (req: ImportResumeRequest) =>
    invoke<ImportResumeResult>('import_library_resume', {
      req: {
        source_path: req.source_path,
        title: req.title ?? null,
        target_role: req.target_role ?? '',
        company: req.company ?? '',
        tags: req.tags ?? [],
        template_id: req.template_id ?? null,
        paper: req.paper ?? null,
        archive_original: req.archive_original ?? true,
      },
    }),
  updateResumeMeta: (
    id: string,
    patch: {
      title?: string;
      target_role?: string;
      company?: string;
      tags?: string[];
      template_id?: string;
      paper?: string;
      font_size?: number;
      pages?: number;
    }
  ) => invoke<ResumeMeta>('update_library_resume_meta', { id, patch }),
  saveResume: (
    id: string,
    req: {
      source: string;
      evidence?: string;
      jd?: string;
      auto_snapshot?: boolean;
      snapshot_label?: string;
    }
  ) => invoke<SaveResponse>('save_library_resume', { id, req }),
  deleteResume: (id: string) => invoke<ResumeMeta[]>('delete_library_resume', { id }),
  createSnapshot: (id: string, label: string) =>
    invoke<SnapshotMeta>('create_resume_snapshot', { id, label }),
  diffVersions: (id: string, fromRef: string, toRef: string) =>
    invoke<DiffResult>('diff_library_versions', { id, fromRef, toRef }),
  diffTwoResumes: (leftId: string, rightId: string) =>
    invoke<DiffResult>('diff_two_library_resumes', { leftId, rightId }),
  tailorResume: (req: TailorResumeRequest) =>
    invoke<ResumeDetail>('tailor_library_resume', {
      req: {
        source_id: req.source_id,
        title: req.title,
        target_role: req.target_role ?? '',
        company: req.company ?? '',
        tags: req.tags ?? [],
        jd: req.jd ?? '',
      },
    }),
  restoreSnapshot: (id: string, snapshotId: string) =>
    invoke<ResumeDetail>('restore_resume_snapshot', { id, snapshotId }),
  lintSource: (source: string, templateId: string, fontSize: number, paper: string) =>
    invoke<LintReport>('lint_resume_source', { source, templateId, fontSize, paper }),
  analyzeAts: (source: string, jd: string, topK?: number) =>
    invoke<AtsMatchReport>('analyze_resume_ats', { source, jd, topK: topK ?? null }),
  auditEvidence: (source: string, evidence: string) =>
    invoke<EvidenceAuditReport>('audit_resume_evidence', { source, evidence }),
  compileResume: (id: string) => invoke<BuildResponse>('compile_library_resume', { id }),
  setAvatar: (id: string, sourcePath: string) =>
    invoke<ResumeMeta>('set_library_resume_avatar', { id, sourcePath }),
  exportPdf: (id: string, destPath: string) =>
    invoke<string>('export_resume_pdf', { id, destPath }),
  exportBundle: (id: string, destZip: string) =>
    invoke<string>('export_library_bundle', { id, destZip }),
  renderAtsText: (source: string) => invoke<string>('render_resume_ats_text', { source }),
  exportAtsText: (id: string, destPath: string) =>
    invoke<string>('export_resume_ats_text', { id, destPath }),
  exportHtml: (id: string, destPath: string) =>
    invoke<string>('export_resume_html', { id, destPath }),
  exportTex: (id: string, destPath: string) =>
    invoke<string>('export_resume_tex', { id, destPath }),
  previewRedacted: (source: string, options: RedactionOptions) =>
    invoke<RedactionReport>('preview_redacted_resume', { source, options }),
  exportRedactedMarkdown: (content: string, destPath: string) =>
    invoke<string>('export_redacted_markdown', { content, destPath }),
  listDocs: () => invoke<LibraryDoc[]>('list_library_docs'),
  importDocFile: (
    filePath: string,
    title: string | null,
    category: string,
    notes: string,
    tags: string[]
  ) => invoke<LibraryDoc>('import_library_doc', { filePath, title, category, notes, tags }),
  importDocBase64: (
    filename: string,
    base64Data: string,
    title: string | null,
    category: string,
    notes: string,
    tags: string[]
  ) =>
    invoke<LibraryDoc>('import_library_doc_base64', {
      filename,
      base64Data,
      title,
      category,
      notes,
      tags,
    }),
  getDocPreview: (docId: string) => invoke<DocPreview>('get_library_doc_preview', { docId }),
  updateDocMeta: (
    docId: string,
    patch: {
      title?: string;
      category?: string;
      notes?: string;
      tags?: string[];
      linked_resume_ids?: string[];
    }
  ) => invoke<LibraryDoc>('update_library_doc_meta', { docId, patch }),
  deleteDoc: (docId: string) => invoke<LibraryDoc[]>('delete_library_doc', { docId }),
  installCustomLogo: (filePath: string, id?: string) =>
    invoke<LogoApiItem[]>('install_custom_logo', { filePath, id: id ?? null }),
  readAssetDataUrl: (path: string) => invoke<string>('read_asset_data_url', { path }),
  getTemplateThumbnail: (filename: string) =>
    invoke<string>('get_template_thumbnail', { filename }),
};
