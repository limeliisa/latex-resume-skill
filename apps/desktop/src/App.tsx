import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
import {
  AlertTriangle,
  Bold,
  Code2,
  Command,
  Eye,
  Image as ImageIcon,
  LayoutTemplate,
  Link2,
  PanelLeft,
  Pencil,
  Redo2,
  Settings,
  Sparkles,
  Undo2,
  UserCircle2,
} from 'lucide-react';
import {
  desktopApi,
  isTauriRuntime,
  type AtsMatchReport,
  type BootstrapPayload,
  type DesktopPreferences,
  type DiffResult,
  type DocPreview,
  type DoctorReport,
  type EvidenceAuditReport,
  type LibraryDoc,
  type LintReport,
  type LogoApiItem,
  type ResumeDetail,
  type ResumeMeta,
  type TemplateApiItem,
  type VerificationReport,
} from './lib/tauri';
import {
  TiptapPaperEditor,
  type PaperEditorHandle,
  type SelectionState,
} from './components/TiptapPaperEditor';
import { Sidebar } from './components/Sidebar';
import { PreviewPane } from './components/PreviewPane';
import {
  DiffModal,
  DocViewerModal,
  DoctorDiagnosticsModal,
  EditMetaModal,
  EvidenceAuditModal,
  ImportResumeModal,
  LinkModal,
  LogoPickerModal,
  NewResumeModal,
  QuickSwitcherModal,
  RedactExportModal,
  SettingsModal,
  TailorResumeModal,
  TemplateDrawerModal,
} from './components/Modals';
import { classifyShortcut, formatSnapshotLabel } from './lib/shortcuts';
import { toggleResumeLink } from './lib/docsHub';
import {
  appendEvidenceBlock,
  buildBatchStarTemplates,
  buildStarClaimTemplate,
  dedupeMetricClaims,
  lineOffsetRange,
} from './lib/evidenceHelpers';
import {
  DEFAULT_SPLIT_RATIO,
  SPLIT_STORAGE_KEY,
  clampSplitRatio,
  computeSplitRatioFromPointer,
} from './lib/workspaceUi';

const DEFAULT_SELECTION: SelectionState = {
  bold: false,
  fontSize: null,
  logoSize: null,
  isLogo: false,
  isLink: false,
  linkHref: '',
};

const DEFAULT_PREFERENCES: DesktopPreferences = {
  theme: 'system',
  auto_save_ms: 650,
  default_paper: 'a4',
  default_engine: 'auto',
};

const DEMO_BOOTSTRAP: BootstrapPayload = {
  version: '0.9.0',
  library_root: 'private/library',
  skill_dir: 'skills/latex-resume',
  preferences: DEFAULT_PREFERENCES,
  doctor: {
    ready: true,
    runtime: 'browser-preview-mock',
    version: '0.9.0',
    skill_dir: 'skills/latex-resume',
    workspace: '.',
    engine: 'tectonic',
    engine_path: 'tectonic',
    fonts_ready: true,
    templates_count: 1,
    logos_count: 0,
    missing: [],
  },
  templates: [
    {
      id: 'classic',
      name: '经典单栏',
      english_name: 'Classic',
      category: 'general',
      category_label: '通用工程',
      description: '简洁单栏中文/英文通用模板',
      thumbnail: 'classic.png',
      thumbnails: { zh: 'classic.png', en: 'classic-en.png' },
      layout: {
        columns: 1,
        header_align: 'center',
        section_style: 'rule',
        accent_color: '#1f2937',
        body_color: '#262626',
        muted_color: '#5a6472',
        link_color: '#1d4ed8',
        english_font: 'sans',
        name_size: 22,
        section_size: 13,
        margins: { top: 10, bottom: 10, left: 10, right: 10 },
      },
    },
  ],
  logos: [],
  resumes: [
    {
      id: 'starter-zh',
      title: '中文示例简历（虚构）',
      target_role: '软件工程师',
      company: '星澜实验室',
      tags: ['示例', 'Rust'],
      lang: 'zh',
      template_id: 'classic',
      paper: 'a4',
      font_size: 10.5,
      pages: 1,
      avatar: null,
      created_at: '2026-12-27T10:00:00Z',
      updated_at: '2026-12-27T10:00:00Z',
      snapshot_count: 1,
      last_build_passed: true,
      last_build_at: '2026-12-27T10:00:00Z',
    },
  ],
  active_resume_id: 'starter-zh',
  active_resume: {
    meta: {
      id: 'starter-zh',
      title: '中文示例简历（虚构）',
      target_role: '软件工程师',
      company: '星澜实验室',
      tags: ['示例', 'Rust'],
      lang: 'zh',
      template_id: 'classic',
      paper: 'a4',
      font_size: 10.5,
      pages: 1,
      avatar: null,
      created_at: '2026-12-27T10:00:00Z',
      updated_at: '2026-12-27T10:00:00Z',
      snapshot_count: 1,
      last_build_passed: true,
      last_build_at: '2026-12-27T10:00:00Z',
    },
    source:
      '# 林知遥（虚构示例）\n杭州 · example@example.com · [作品集](https://example.com)\n## 工作经历\n### 星澜实验室（虚构） | 软件工程师 | 2024.07–2026.09\n- 负责知识检索工具的服务端与界面开发，建立包含 **120 个场景** 的回归集。\n## 教育经历\n### 明川学院（虚构） | 计算机科学学士 | 2020.09–2024.06\n主修：数据结构、数据库、软件工程。\n',
    evidence: '# 证据台账\n记录真实量化依据与待确认问题。\n',
    jd: '# 目标岗位 JD\n在此粘贴目标 JD 文本。\n',
    snapshots: [],
    latest_verification: null,
    preview_files: [],
    pdf_path: null,
    tex_path: null,
  },
  docs: [],
};

export default function App() {
  const editorRef = useRef<PaperEditorHandle | null>(null);
  const sourceTextareaRef = useRef<HTMLTextAreaElement | null>(null);
  const debounceTimerRef = useRef<number | null>(null);
  const pendingDraftRef = useRef<{
    resumeId: string;
    source: string;
    evidence: string;
    jd: string;
  } | null>(null);
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [libraryRoot, setLibraryRoot] = useState('');
  const [preferences, setPreferences] = useState<DesktopPreferences>(DEFAULT_PREFERENCES);
  const [doctor, setDoctor] = useState<DoctorReport | null>(null);
  const [templates, setTemplates] = useState<TemplateApiItem[]>([]);
  const [logos, setLogos] = useState<LogoApiItem[]>([]);
  const [resumes, setResumes] = useState<ResumeMeta[]>([]);
  const [docs, setDocs] = useState<LibraryDoc[]>([]);
  const [activeResume, setActiveResume] = useState<ResumeDetail | null>(null);

  const [source, setSource] = useState('');
  const [evidence, setEvidence] = useState('');
  const [jd, setJd] = useState('');
  const [docTab, setDocTab] = useState<'resume' | 'evidence' | 'jd'>('resume');
  const [editMode, setEditMode] = useState<'wysiwyg' | 'markdown'>('wysiwyg');
  const [selection, setSelection] = useState<SelectionState>(DEFAULT_SELECTION);
  const [lint, setLint] = useState<LintReport | null>(null);
  const [atsReport, setAtsReport] = useState<AtsMatchReport | null>(null);
  const [evidenceAudit, setEvidenceAudit] = useState<EvidenceAuditReport | null>(null);
  const [previewUrls, setPreviewUrls] = useState<string[]>([]);
  const [verification, setVerification] = useState<VerificationReport | null>(null);

  const [saving, setSaving] = useState(false);
  const [building, setBuilding] = useState(false);
  const [settingUp, setSettingUp] = useState(false);
  const [dirtySinceBuild, setDirtySinceBuild] = useState(false);
  const [toast, setToast] = useState<{ kind: 'ok' | 'danger' | 'neutral'; text: string } | null>(
    null
  );
  const [buildError, setBuildError] = useState<string | null>(null);

  const [showNewModal, setShowNewModal] = useState(false);
  const [showImportModal, setShowImportModal] = useState(false);
  const [showEditMetaModal, setShowEditMetaModal] = useState(false);
  const [showQuickSwitcher, setShowQuickSwitcher] = useState(false);
  const [showSettingsModal, setShowSettingsModal] = useState(false);
  const [showEvidenceAuditModal, setShowEvidenceAuditModal] = useState(false);
  const [showRedactModal, setShowRedactModal] = useState(false);
  const [showDoctorModal, setShowDoctorModal] = useState(false);
  const [showTemplates, setShowTemplates] = useState(false);
  const [splitRatio, setSplitRatio] = useState<number>(() => {
    try {
      const saved = window.localStorage.getItem(SPLIT_STORAGE_KEY);
      return saved ? clampSplitRatio(Number(saved)) : DEFAULT_SPLIT_RATIO;
    } catch {
      return DEFAULT_SPLIT_RATIO;
    }
  });
  const [resizingSplit, setResizingSplit] = useState(false);
  const workbenchRef = useRef<HTMLElement | null>(null);
  const [showLogos, setShowLogos] = useState(false);
  const [showLinkModal, setShowLinkModal] = useState(false);
  const [diffModal, setDiffModal] = useState<{ diff: DiffResult; canRestore: boolean } | null>(
    null
  );
  const [tailorBaseMeta, setTailorBaseMeta] = useState<ResumeMeta | null>(null);
  const [docPreviewModal, setDocPreviewModal] = useState<DocPreview | null>(null);

  const flash = useCallback((kind: 'ok' | 'danger' | 'neutral', text: string) => {
    setToast({ kind, text });
    window.setTimeout(() => {
      setToast((cur) => (cur?.text === text ? null : cur));
    }, 3600);
  }, []);

  const loadPreviewImagesFromDetail = useCallback(async (detail: ResumeDetail) => {
    if (!isTauriRuntime() || detail.preview_files.length === 0) {
      setPreviewUrls([]);
      return;
    }
    const urls: string[] = [];
    for (const file of detail.preview_files) {
      try {
        urls.push(await desktopApi.readAssetDataUrl(file));
      } catch {
        // ignore missing preview file
      }
    }
    setPreviewUrls(urls);
  }, []);

  const applyActiveResume = useCallback(
    async (detail: ResumeDetail) => {
      setActiveResume(detail);
      setSource(detail.source);
      setEvidence(detail.evidence);
      setJd(detail.jd);
      setVerification(detail.latest_verification);
      setDirtySinceBuild(false);
      setBuildError(null);
      await loadPreviewImagesFromDetail(detail);
      if (isTauriRuntime()) {
        try {
          const l = await desktopApi.lintSource(
            detail.source,
            detail.meta.template_id,
            detail.meta.font_size,
            detail.meta.paper
          );
          setLint(l);
        } catch {
          // ignore
        }
      }
    },
    [loadPreviewImagesFromDetail]
  );

  const applyBootstrap = useCallback(
    async (payload: BootstrapPayload) => {
      setLibraryRoot(payload.library_root);
      if (payload.preferences) {
        setPreferences(payload.preferences);
      }
      setDoctor(payload.doctor);
      setTemplates(payload.templates);
      setLogos(payload.logos);
      setResumes(payload.resumes);
      setDocs(payload.docs);
      if (payload.active_resume) {
        await applyActiveResume(payload.active_resume);
      } else {
        setActiveResume(null);
      }
    },
    [applyActiveResume]
  );

  useEffect(() => {
    (async () => {
      try {
        if (!isTauriRuntime()) {
          await applyBootstrap(DEMO_BOOTSTRAP);
          return;
        }
        const payload = await desktopApi.bootstrap();
        await applyBootstrap(payload);
      } catch (err) {
        flash('danger', `初始化失败：${err instanceof Error ? err.message : String(err)}`);
      }
    })();
  }, [applyBootstrap, flash]);

  // Apply UI theme (light / dark / follow OS prefers-color-scheme)
  useEffect(() => {
    const apply = () => {
      const resolved =
        preferences.theme === 'system'
          ? window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches
            ? 'dark'
            : 'light'
          : preferences.theme;
      document.documentElement.dataset.theme = resolved;
    };
    apply();
    if (preferences.theme === 'system' && window.matchMedia) {
      const mq = window.matchMedia('(prefers-color-scheme: dark)');
      mq.addEventListener('change', apply);
      return () => mq.removeEventListener('change', apply);
    }
  }, [preferences.theme]);

  // Debounced live offline ATS match calculation whenever resume source or JD changes
  useEffect(() => {
    if (!activeResume) {
      setAtsReport(null);
      return;
    }
    if (!isTauriRuntime()) return;
    let cancelled = false;
    const timer = window.setTimeout(async () => {
      try {
        const rep = await desktopApi.analyzeAts(source, jd, 30);
        if (!cancelled) setAtsReport(rep);
      } catch {
        // ignore transient errors
      }
    }, 350);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [activeResume, jd, source]);

  // Debounced live offline evidence claim cross-check whenever resume or evidence ledger changes
  useEffect(() => {
    if (!activeResume) {
      setEvidenceAudit(null);
      return;
    }
    if (!isTauriRuntime()) return;
    let cancelled = false;
    const timer = window.setTimeout(async () => {
      try {
        const rep = await desktopApi.auditEvidence(source, evidence);
        if (!cancelled) setEvidenceAudit(rep);
      } catch {
        // ignore transient errors
      }
    }, 350);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [activeResume, evidence, source]);

  const activeTemplate = useMemo(
    () => templates.find((t) => t.id === activeResume?.meta.template_id) || templates[0],
    [templates, activeResume?.meta.template_id]
  );

  const runCompile = useCallback(
    async (resumeId: string) => {
      if (!isTauriRuntime()) return;
      setBuilding(true);
      setBuildError(null);
      try {
        const res = await desktopApi.compileResume(resumeId);
        setVerification(res.report);
        setPreviewUrls(res.preview_data_urls);
        setDirtySinceBuild(false);
        setActiveResume((cur) => (cur && cur.meta.id === resumeId ? { ...cur, meta: res.meta } : cur));
        setResumes((prev) => prev.map((r) => (r.id === resumeId ? res.meta : r)));
        if (!res.ok) {
          setBuildError('PDF 编译已完成，但机器校验存在未通过项，请展开校验报告排查。');
        }
      } catch (err) {
        setBuildError(err instanceof Error ? err.message : String(err));
      } finally {
        setBuilding(false);
      }
    },
    []
  );

  const persistAndCompile = useCallback(
    async (
      nextSource: string,
      nextEvidence: string,
      nextJd: string,
      triggerCompile: boolean,
      autoSnapshot = true
    ) => {
      if (!activeResume || !isTauriRuntime()) return;
      if (debounceTimerRef.current) {
        window.clearTimeout(debounceTimerRef.current);
        debounceTimerRef.current = null;
      }
      pendingDraftRef.current = null;
      const rid = activeResume.meta.id;
      setSaving(true);
      try {
        const saved = await desktopApi.saveResume(rid, {
          source: nextSource,
          evidence: nextEvidence,
          jd: nextJd,
          auto_snapshot: autoSnapshot,
        });
        setLint(saved.lint);
        setResumes((prev) => prev.map((r) => (r.id === rid ? saved.meta : r)));
        setActiveResume((cur) => {
          if (!cur || cur.meta.id !== rid) return cur;
          const snapshots = saved.snapshot ? [saved.snapshot, ...cur.snapshots] : cur.snapshots;
          return { ...cur, meta: saved.meta, snapshots };
        });
        if (triggerCompile && saved.lint.valid && doctor?.ready) {
          await runCompile(rid);
        }
      } catch (err) {
        flash('danger', `保存失败：${err instanceof Error ? err.message : String(err)}`);
      } finally {
        setSaving(false);
      }
    },
    [activeResume, doctor?.ready, flash, runCompile]
  );

  const flushPendingSave = useCallback(async () => {
    if (debounceTimerRef.current) {
      window.clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }
    const pending = pendingDraftRef.current;
    if (!pending || !isTauriRuntime()) return;
    pendingDraftRef.current = null;
    try {
      const saved = await desktopApi.saveResume(pending.resumeId, {
        source: pending.source,
        evidence: pending.evidence,
        jd: pending.jd,
        auto_snapshot: false,
      });
      setResumes((prev) => prev.map((r) => (r.id === pending.resumeId ? saved.meta : r)));
    } catch {
      // ignore flush error so user can still switch safely
    }
  }, []);

  const handleSelectResume = useCallback(
    async (id: string) => {
      if (!isTauriRuntime()) return;
      if (activeResume?.meta.id === id) return;
      await flushPendingSave();
      try {
        const detail = await desktopApi.openResume(id);
        await applyActiveResume(detail);
      } catch (err) {
        flash('danger', err instanceof Error ? err.message : String(err));
      }
    },
    [activeResume?.meta.id, applyActiveResume, flash, flushPendingSave]
  );

  const handleQuickSnapshot = useCallback(async () => {
    if (!activeResume || !isTauriRuntime()) return;
    const rid = activeResume.meta.id;
    try {
      await flushPendingSave();
      await desktopApi.saveResume(rid, {
        source,
        evidence,
        jd,
        auto_snapshot: false,
      });
      const snap = await desktopApi.createSnapshot(rid, formatSnapshotLabel());
      setActiveResume((cur) =>
        cur && cur.meta.id === rid ? { ...cur, snapshots: [snap, ...cur.snapshots] } : cur
      );
      setResumes(await desktopApi.listResumes());
      flash('ok', `已保存里程碑快照：${snap.label}`);
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  }, [activeResume, evidence, flash, flushPendingSave, jd, source]);

  const scheduleAutoSave = useCallback(
    (nextSource: string, nextEvidence: string, nextJd: string, compile: boolean) => {
      if (compile) setDirtySinceBuild(true);
      if (activeResume) {
        pendingDraftRef.current = {
          resumeId: activeResume.meta.id,
          source: nextSource,
          evidence: nextEvidence,
          jd: nextJd,
        };
      }
      if (debounceTimerRef.current) window.clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = window.setTimeout(() => {
        void persistAndCompile(nextSource, nextEvidence, nextJd, compile, false);
      }, preferences.auto_save_ms);
    },
    [activeResume, persistAndCompile, preferences.auto_save_ms]
  );

  // Global desktop shortcuts: Cmd/Ctrl+S save+compile, Cmd/Ctrl+Shift+S snapshot, Cmd/Ctrl+K quick switcher, Esc close modals
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const action = classifyShortcut(e);
      if (!action) return;
      if (action === 'save') {
        e.preventDefault();
        void persistAndCompile(source, evidence, jd, true, true);
        flash('ok', '已保存并触发 LaTeX 预览');
      } else if (action === 'snapshot' && activeResume) {
        e.preventDefault();
        void handleQuickSnapshot();
      } else if (action === 'quick-switch') {
        e.preventDefault();
        setShowQuickSwitcher((v) => !v);
      } else if (action === 'compile' && activeResume) {
        e.preventDefault();
        void persistAndCompile(source, evidence, jd, true, false);
      } else if (action === 'close-modals') {
        setShowQuickSwitcher(false);
        setShowSettingsModal(false);
        setShowEvidenceAuditModal(false);
        setShowRedactModal(false);
        setShowDoctorModal(false);
        setShowEditMetaModal(false);
        setShowImportModal(false);
        setShowNewModal(false);
        setShowTemplates(false);
        setShowLogos(false);
        setShowLinkModal(false);
        setTailorBaseMeta(null);
        setDiffModal(null);
        setDocPreviewModal(null);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [activeResume, evidence, flash, handleQuickSnapshot, jd, persistAndCompile, source]);

  const handleMetaUpdate = async (
    patch: {
      title?: string;
      target_role?: string;
      company?: string;
      tags?: string[];
      template_id?: string;
      paper?: string;
      font_size?: number;
      pages?: number;
    },
    recompile = true
  ) => {
    if (!activeResume) return;
    if (!isTauriRuntime()) {
      setActiveResume((cur) => (cur ? { ...cur, meta: { ...cur.meta, ...patch } } : cur));
      return;
    }
    try {
      const updated = await desktopApi.updateResumeMeta(activeResume.meta.id, patch);
      setActiveResume((cur) => (cur ? { ...cur, meta: updated } : cur));
      setResumes((prev) => prev.map((r) => (r.id === updated.id ? updated : r)));
      if (recompile) {
        setDirtySinceBuild(true);
        if (doctor?.ready) {
          await runCompile(updated.id);
        }
      } else {
        flash('ok', '已更新简历元信息');
      }
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  const handleRunSetup = async () => {
    if (!isTauriRuntime()) return;
    setSettingUp(true);
    try {
      const rep = await desktopApi.runSetup();
      setDoctor(rep);
      flash('ok', '纯 Rust 排版环境（Tectonic + 静态 Noto 字体）准备就绪！');
      if (activeResume && rep.ready) {
        await runCompile(activeResume.meta.id);
      }
    } catch (err) {
      flash('danger', `环境准备失败：${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setSettingUp(false);
    }
  };

  const handleExportPdf = async () => {
    if (!activeResume || !isTauriRuntime()) return;
    const dest = await saveDialog({
      defaultPath: `${activeResume.meta.id}.pdf`,
      filters: [{ name: 'PDF Document', extensions: ['pdf'] }],
    });
    if (!dest) return;
    try {
      await desktopApi.exportPdf(activeResume.meta.id, dest);
      flash('ok', `PDF 已导出至 ${dest}`);
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  const handleExportBundle = async () => {
    if (!activeResume || !isTauriRuntime()) return;
    await flushPendingSave();
    const dest = await saveDialog({
      defaultPath: `${activeResume.meta.id}-bundle.zip`,
      filters: [{ name: 'ZIP Archive', extensions: ['zip'] }],
    });
    if (!dest) return;
    try {
      await desktopApi.exportBundle(activeResume.meta.id, dest);
      flash('ok', `完整归档已导出至 ${dest}`);
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  const handleExportHtml = async () => {
    if (!activeResume || !isTauriRuntime()) return;
    await flushPendingSave();
    const dest = await saveDialog({
      defaultPath: `${activeResume.meta.id}.html`,
      filters: [{ name: 'HTML Document', extensions: ['html'] }],
    });
    if (!dest) return;
    try {
      await desktopApi.exportHtml(activeResume.meta.id, dest);
      flash('ok', `独立 HTML 已导出至 ${dest}`);
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  const handleExportAtsText = async () => {
    if (!activeResume || !isTauriRuntime()) return;
    await flushPendingSave();
    const dest = await saveDialog({
      defaultPath: `${activeResume.meta.id}-ats.txt`,
      filters: [{ name: 'ATS Plain Text', extensions: ['txt'] }],
    });
    if (!dest) return;
    try {
      await desktopApi.exportAtsText(activeResume.meta.id, dest);
      flash('ok', `ATS 纯文本已导出至 ${dest}`);
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  const handleExportTex = async () => {
    if (!activeResume || !isTauriRuntime()) return;
    await flushPendingSave();
    const dest = await saveDialog({
      defaultPath: `${activeResume.meta.id}.tex`,
      filters: [{ name: 'LaTeX Source', extensions: ['tex'] }],
    });
    if (!dest) return;
    try {
      await desktopApi.exportTex(activeResume.meta.id, dest);
      flash('ok', `可编辑 LaTeX 源码已导出至 ${dest}`);
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  const handleCopyAtsText = async () => {
    if (!navigator.clipboard) {
      flash('danger', '当前环境不支持自动写入剪贴板');
      return;
    }
    try {
      const text = isTauriRuntime() ? await desktopApi.renderAtsText(source) : source;
      await navigator.clipboard.writeText(text);
      flash('ok', `已复制 ATS 纯文本（${text.length} 字符，可直接粘贴至网申系统）`);
    } catch (err) {
      flash('danger', `复制 ATS 纯文本失败：${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const handleImportDocDialog = async () => {
    if (!isTauriRuntime()) return;
    const picked = await openDialog({
      multiple: true,
      filters: [
        { name: '简历与文档', extensions: ['pdf', 'png', 'jpg', 'jpeg', 'svg', 'md', 'txt'] },
      ],
    });
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    for (const filePath of paths) {
      try {
        const lower = filePath.toLowerCase();
        const cat = lower.endsWith('.pdf') ? 'original-resume' : lower.endsWith('.svg') ? 'asset' : 'work-doc';
        const doc = await desktopApi.importDocFile(filePath, null, cat, '', []);
        setDocs((prev) => [doc, ...prev]);
      } catch (err) {
        flash('danger', `导入失败：${err instanceof Error ? err.message : String(err)}`);
      }
    }
    flash('ok', `已导入 ${paths.length} 份本地资料文档`);
  };

  const handleDropFiles = async (files: FileList) => {
    if (!isTauriRuntime()) return;
    let imported = 0;
    for (const file of Array.from(files)) {
      try {
        const buf = await file.arrayBuffer();
        const bytes = new Uint8Array(buf);
        let binary = '';
        for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
        const b64 = btoa(binary);
        const lower = file.name.toLowerCase();
        const cat = lower.endsWith('.pdf') ? 'original-resume' : lower.endsWith('.svg') ? 'asset' : 'work-doc';
        const doc = await desktopApi.importDocBase64(file.name, b64, null, cat, '', []);
        setDocs((prev) => [doc, ...prev]);
        imported++;
      } catch (err) {
        flash('danger', `${file.name} 导入失败：${err instanceof Error ? err.message : String(err)}`);
      }
    }
    if (imported > 0) flash('ok', `已拖拽导入 ${imported} 份文档`);
  };

  const handleToggleLinkDoc = async (docId: string) => {
    if (!activeResume) return;
    const target = docs.find((d) => d.id === docId);
    if (!target) return;
    const nextLinked = toggleResumeLink(target.linked_resume_ids, activeResume.meta.id);
    const linkedNow = nextLinked.includes(activeResume.meta.id);
    if (!isTauriRuntime()) {
      const updated = { ...target, linked_resume_ids: nextLinked };
      setDocs((prev) => prev.map((d) => (d.id === docId ? updated : d)));
      setDocPreviewModal((cur) => (cur && cur.doc.id === docId ? { ...cur, doc: updated } : cur));
      flash('ok', linkedNow ? '已关联到当前简历' : '已取消与当前简历的关联');
      return;
    }
    try {
      const updated = await desktopApi.updateDocMeta(docId, { linked_resume_ids: nextLinked });
      setDocs((prev) => prev.map((d) => (d.id === docId ? updated : d)));
      setDocPreviewModal((cur) => (cur && cur.doc.id === docId ? { ...cur, doc: updated } : cur));
      flash('ok', linkedNow ? `已关联「${updated.title}」到当前简历` : `已取消关联「${updated.title}」`);
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveDocMeta = async (docId: string, patch: { notes: string; tags: string[] }) => {
    const target = docs.find((d) => d.id === docId);
    if (!target) return;
    if (!isTauriRuntime()) {
      const updated = { ...target, notes: patch.notes, tags: patch.tags };
      setDocs((prev) => prev.map((d) => (d.id === docId ? updated : d)));
      setDocPreviewModal((cur) => (cur && cur.doc.id === docId ? { ...cur, doc: updated } : cur));
      flash('ok', '已更新资料备注与标签');
      return;
    }
    try {
      const updated = await desktopApi.updateDocMeta(docId, patch);
      setDocs((prev) => prev.map((d) => (d.id === docId ? updated : d)));
      setDocPreviewModal((cur) => (cur && cur.doc.id === docId ? { ...cur, doc: updated } : cur));
      flash('ok', `已更新「${updated.title}」的备注与标签`);
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  const handleSetAvatar = async () => {
    if (!activeResume || !isTauriRuntime()) return;
    const picked = await openDialog({
      multiple: false,
      filters: [{ name: '头像图片 / PDF', extensions: ['png', 'jpg', 'jpeg', 'pdf'] }],
    });
    if (!picked || Array.isArray(picked)) return;
    try {
      const updated = await desktopApi.setAvatar(activeResume.meta.id, picked);
      setActiveResume((cur) => (cur ? { ...cur, meta: updated } : cur));
      if (updated.avatar && !source.includes('![avatar:')) {
        const lines = source.split('\n');
        lines.splice(1, 0, `![avatar:${updated.avatar}]`);
        const next = lines.join('\n');
        setSource(next);
        await persistAndCompile(next, evidence, jd, true, true);
      } else if (doctor?.ready) {
        await runCompile(updated.id);
      }
      flash('ok', '头像已更新并重新排版');
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  const handleInstallCustomLogo = async () => {
    if (!isTauriRuntime()) return;
    const picked = await openDialog({
      multiple: false,
      filters: [{ name: 'SVG Vector Logo', extensions: ['svg'] }],
    });
    if (!picked || Array.isArray(picked)) return;
    try {
      const updatedLogos = await desktopApi.installCustomLogo(picked);
      setLogos(updatedLogos);
      flash('ok', '自定义 SVG 图标已校验并安装到图标库');
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  const handleChangeLibraryDir = async () => {
    if (!isTauriRuntime()) return;
    const picked = await openDialog({ directory: true, multiple: false });
    if (!picked || Array.isArray(picked)) return;
    try {
      const payload = await desktopApi.setLibraryDir(picked);
      await applyBootstrap(payload);
      flash('ok', `已切换简历库目录至 ${picked}`);
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  useEffect(() => {
    if (!resizingSplit) return;
    const onMove = (e: MouseEvent) => {
      const el = workbenchRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      const sbWidth = sidebarOpen ? 272 : 0;
      const next = computeSplitRatioFromPointer(e.clientX, rect.left, rect.width, sbWidth);
      setSplitRatio(next);
    };
    const onUp = () => {
      setResizingSplit(false);
      document.body.style.userSelect = '';
    };
    document.body.style.userSelect = 'none';
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
    return () => {
      document.body.style.userSelect = '';
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
  }, [resizingSplit, sidebarOpen]);

  useEffect(() => {
    try {
      window.localStorage.setItem(SPLIT_STORAGE_KEY, String(splitRatio));
    } catch {
      // ignore storage restrictions
    }
  }, [splitRatio]);

  const handleOpenLibraryDir = async () => {
    if (!isTauriRuntime()) return;
    try {
      await desktopApi.openLibraryDir();
    } catch (err) {
      flash('danger', err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="topbar-left">
          <button
            className="btn ghost icon-only"
            title="折叠 / 展开左侧简历与资料库"
            onClick={() => setSidebarOpen((v) => !v)}
          >
            <PanelLeft size={16} />
          </button>
          <div className="brand-badge">
            <span className="brand-mark">TeX</span>
            <span>LaTeX Resume Studio</span>
          </div>
          {activeResume && (
            <button
              className="resume-title-pill editable"
              title="点击编辑简历名称、岗位、公司与标签"
              onClick={() => setShowEditMetaModal(true)}
            >
              <span>{activeResume.meta.title}</span>
              <Pencil size={11} />
            </button>
          )}
          <button
            className="btn ghost"
            style={{ height: 26, padding: '0 8px', fontSize: 12 }}
            title="快速切换简历 (Cmd/Ctrl+K)"
            onClick={() => setShowQuickSwitcher(true)}
          >
            <Command size={12} /> K
          </button>
        </div>

        <div className="topbar-center">
          <button className="btn" onClick={() => setShowTemplates(true)} disabled={!activeResume}>
            <LayoutTemplate size={14} /> {activeTemplate?.name || '模板'}
          </button>
          <select
            className="select"
            value={activeResume?.meta.paper || 'a4'}
            disabled={!activeResume}
            onChange={(e) => void handleMetaUpdate({ paper: e.target.value })}
          >
            <option value="a4">A4</option>
            <option value="letter">US Letter</option>
          </select>
          <select
            className="select"
            value={String(activeResume?.meta.font_size || 10.5)}
            disabled={!activeResume}
            onChange={(e) => void handleMetaUpdate({ font_size: Number(e.target.value) })}
          >
            {[8.5, 9, 9.5, 10, 10.5, 11, 11.5, 12, 13, 14].map((pt) => (
              <option key={pt} value={pt}>
                {pt} pt
              </option>
            ))}
          </select>
          <select
            className="select"
            value={String(activeResume?.meta.pages || 1)}
            disabled={!activeResume}
            onChange={(e) => void handleMetaUpdate({ pages: Number(e.target.value) })}
          >
            {[1, 2, 3].map((p) => (
              <option key={p} value={p}>
                目标 {p} 页
              </option>
            ))}
          </select>
        </div>

        <div className="topbar-right">
          {toast && <span className={`status-pill ${toast.kind}`}>{toast.text}</span>}
          {!toast && saving && <span className="status-pill neutral">自动保存中...</span>}
          {doctor && (
            <button
              type="button"
              className={`status-pill ${doctor.ready ? 'ok' : 'warn'}`}
              style={{ border: 'none', cursor: 'pointer' }}
              title="点击查看本地环境诊断详情并复制脱敏报告"
              onClick={() => setShowDoctorModal(true)}
            >
              <Sparkles size={12} /> {doctor.ready ? `Rust · ${doctor.engine}` : '需准备引擎'}
            </button>
          )}
          <button
            className="btn ghost icon-only"
            title="桌面端偏好设置、深色主题与整库备份"
            onClick={() => setShowSettingsModal(true)}
          >
            <Settings size={15} />
          </button>
        </div>
      </header>

      {doctor && !doctor.ready && (
        <div className="doctor-banner">
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
            <AlertTriangle size={14} /> 检测到本地缺少：{doctor.missing.join('、')}
            （不影响编辑，排版导出前需一键安装）
          </span>
          <button className="btn primary" onClick={handleRunSetup} disabled={settingUp}>
            {settingUp ? '正在安装...' : '一键安装 Tectonic 与字体'}
          </button>
        </div>
      )}

      <main
        ref={workbenchRef}
        className={`workbench ${sidebarOpen ? '' : 'sidebar-collapsed'}`}
        style={
          {
            '--editor-fr': `${splitRatio}fr`,
            '--preview-fr': `${Number((1 - splitRatio).toFixed(3))}fr`,
          } as React.CSSProperties
        }
      >
        <Sidebar
          libraryRoot={libraryRoot}
          resumes={resumes}
          activeResumeId={activeResume?.meta.id || null}
          snapshots={activeResume?.snapshots || []}
          docs={docs}
          onSelectResume={(id) => void handleSelectResume(id)}
          onNewResume={() => setShowNewModal(true)}
          onImportResume={() => setShowImportModal(true)}
          onDuplicateResume={async (id) => {
            if (!isTauriRuntime()) return;
            if (activeResume?.meta.id === id) {
              await flushPendingSave();
            }
            try {
              const detail = await desktopApi.duplicateResume(id);
              setResumes(await desktopApi.listResumes());
              await applyActiveResume(detail);
              flash('ok', `已复制简历：${detail.meta.title}`);
            } catch (err) {
              flash('danger', err instanceof Error ? err.message : String(err));
            }
          }}
          onTailorResume={(meta) => setTailorBaseMeta(meta)}
          onCompareWithActive={async (otherId) => {
            if (!activeResume || !isTauriRuntime()) return;
            await flushPendingSave();
            try {
              const diff = await desktopApi.diffTwoResumes(otherId, activeResume.meta.id);
              setDiffModal({ diff, canRestore: false });
            } catch (err) {
              flash('danger', err instanceof Error ? err.message : String(err));
            }
          }}
          onDeleteResume={async (id) => {
            if (!isTauriRuntime()) return;
            if (activeResume?.meta.id === id || pendingDraftRef.current?.resumeId === id) {
              if (debounceTimerRef.current) {
                window.clearTimeout(debounceTimerRef.current);
                debounceTimerRef.current = null;
              }
              pendingDraftRef.current = null;
            }
            try {
              const list = await desktopApi.deleteResume(id);
              setResumes(list);
              if (activeResume?.meta.id === id && list[0]) {
                await applyActiveResume(await desktopApi.openResume(list[0].id));
              }
              flash('neutral', '已删除简历');
            } catch (err) {
              flash('danger', err instanceof Error ? err.message : String(err));
            }
          }}
          onCreateSnapshot={async (label) => {
            if (!activeResume || !isTauriRuntime()) return;
            try {
              await desktopApi.saveResume(activeResume.meta.id, {
                source,
                evidence,
                jd,
                auto_snapshot: false,
              });
              const snap = await desktopApi.createSnapshot(activeResume.meta.id, label);
              setActiveResume((cur) => (cur ? { ...cur, snapshots: [snap, ...cur.snapshots] } : cur));
              setResumes(await desktopApi.listResumes());
              flash('ok', `已保存快照：${snap.label}`);
            } catch (err) {
              flash('danger', err instanceof Error ? err.message : String(err));
            }
          }}
          onDiffSnapshot={async (snapshotId) => {
            if (!activeResume || !isTauriRuntime()) return;
            try {
              const diff = await desktopApi.diffVersions(activeResume.meta.id, snapshotId, 'current');
              setDiffModal({ diff, canRestore: true });
            } catch (err) {
              flash('danger', err instanceof Error ? err.message : String(err));
            }
          }}
          onRestoreSnapshot={async (snapshotId) => {
            if (!activeResume || !isTauriRuntime()) return;
            try {
              const restored = await desktopApi.restoreSnapshot(activeResume.meta.id, snapshotId);
              setResumes(await desktopApi.listResumes());
              await applyActiveResume(restored);
              setDiffModal(null);
              flash('ok', '已恢复所选快照（自动保留了恢复前备份）');
              if (doctor?.ready) await runCompile(restored.meta.id);
            } catch (err) {
              flash('danger', err instanceof Error ? err.message : String(err));
            }
          }}
          onImportDocDialog={handleImportDocDialog}
          onDropFiles={handleDropFiles}
          onOpenDoc={async (docId) => {
            if (!isTauriRuntime()) return;
            try {
              const prev = await desktopApi.getDocPreview(docId);
              setDocPreviewModal(prev);
            } catch (err) {
              flash('danger', err instanceof Error ? err.message : String(err));
            }
          }}
          onToggleLinkDoc={(docId) => void handleToggleLinkDoc(docId)}
          onDeleteDoc={async (docId) => {
            if (!isTauriRuntime()) return;
            try {
              setDocs(await desktopApi.deleteDoc(docId));
              flash('neutral', '已删除文档');
            } catch (err) {
              flash('danger', err instanceof Error ? err.message : String(err));
            }
          }}
          onChangeLibraryDir={handleChangeLibraryDir}
          onOpenLibraryDir={handleOpenLibraryDir}
        />

        <section className="editor-pane">
          <div className="pane-header">
            <div className="doc-tabs">
              <button
                className={`doc-tab ${docTab === 'resume' ? 'active' : ''}`}
                onClick={() => setDocTab('resume')}
              >
                简历正文 (resume.md)
              </button>
              <button
                className={`doc-tab ${docTab === 'evidence' ? 'active' : ''}`}
                onClick={() => setDocTab('evidence')}
              >
                STAR 证据台账
              </button>
              <button
                className={`doc-tab ${docTab === 'jd' ? 'active' : ''}`}
                onClick={() => setDocTab('jd')}
              >
                目标岗位 JD
              </button>
            </div>

            {docTab === 'resume' && (
              <div style={{ display: 'flex', gap: 4 }}>
                <button
                  className={`btn ${editMode === 'wysiwyg' ? 'active' : ''}`}
                  style={{ height: 26 }}
                  onClick={() => setEditMode('wysiwyg')}
                >
                  <Eye size={12} /> 所见即所得
                </button>
                <button
                  className={`btn ${editMode === 'markdown' ? 'active' : ''}`}
                  style={{ height: 26 }}
                  onClick={() => setEditMode('markdown')}
                >
                  <Code2 size={12} /> Markdown 源码
                </button>
              </div>
            )}
          </div>

          {docTab === 'resume' && editMode === 'wysiwyg' && (
            <div className="format-toolbar">
              <button
                className="btn ghost icon-only"
                title="撤销"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => editorRef.current?.undo()}
              >
                <Undo2 size={14} />
              </button>
              <button
                className="btn ghost icon-only"
                title="重做"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => editorRef.current?.redo()}
              >
                <Redo2 size={14} />
              </button>
              <span className="toolbar-sep" />
              <button
                className={`btn ghost icon-only ${selection.bold ? 'active' : ''}`}
                title="加粗"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => editorRef.current?.toggleBold()}
              >
                <Bold size={14} />
              </button>
              <button
                className={`btn ghost icon-only ${selection.isLink ? 'active' : ''}`}
                title="设置链接"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setShowLinkModal(true)}
              >
                <Link2 size={14} />
              </button>
              <select
                className="select"
                style={{ height: 26 }}
                value={selection.fontSize ? String(selection.fontSize) : ''}
                onChange={(e) =>
                  editorRef.current?.setFontSize(e.target.value ? Number(e.target.value) : null)
                }
              >
                <option value="">默认字号</option>
                {[8.5, 9, 10, 10.5, 11, 12, 14, 16, 18, 22, 26].map((pt) => (
                  <option key={pt} value={pt}>
                    选区 {pt}pt
                  </option>
                ))}
              </select>
              <span className="toolbar-sep" />
              <button className="btn" style={{ height: 26 }} onClick={() => setShowLogos(true)}>
                <ImageIcon size={13} /> 插入图标
              </button>
              {selection.isLogo && (
                <label style={{ fontSize: 11.5, display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                  图标大小
                  <input
                    className="input"
                    type="number"
                    min={8}
                    max={48}
                    step={0.5}
                    style={{ width: 62, height: 26 }}
                    value={selection.logoSize ?? 14}
                    onChange={(e) => editorRef.current?.setLogoSize(Number(e.target.value) || 14)}
                  />
                  pt
                </label>
              )}
              <button className="btn" style={{ height: 26 }} onClick={handleSetAvatar}>
                <UserCircle2 size={13} /> 头像
              </button>
              <select
                className="select"
                style={{ height: 26 }}
                value=""
                onChange={(e) => {
                  const val = e.target.value as 'section' | 'entry' | 'paragraph' | 'bullet' | '';
                  if (val) editorRef.current?.insertBlock(val);
                }}
              >
                <option value="">+ 插入块</option>
                <option value="section">章节标题 (##)</option>
                <option value="entry">经历三栏 (###)</option>
                <option value="bullet">要点条目 (-)</option>
                <option value="paragraph">普通段落</option>
              </select>
            </div>
          )}

          <div className="editor-scroll">
            {docTab === 'resume' && editMode === 'wysiwyg' && (
              <TiptapPaperEditor
                ref={editorRef}
                source={source}
                logos={logos}
                template={activeTemplate}
                onChange={(md) => {
                  setSource(md);
                  scheduleAutoSave(md, evidence, jd, true);
                }}
                onSelection={setSelection}
                onError={(msg) => {
                  flash('danger', `${msg}（已切换至源码模式排查）`);
                  setEditMode('markdown');
                }}
              />
            )}

            {docTab === 'resume' && editMode === 'markdown' && (
              <textarea
                ref={sourceTextareaRef}
                className="source-textarea"
                value={source}
                onChange={(e) => {
                  const v = e.target.value;
                  setSource(v);
                  scheduleAutoSave(v, evidence, jd, true);
                }}
              />
            )}

            {docTab === 'evidence' && (
              <textarea
                className="source-textarea"
                value={evidence}
                placeholder="在此记录 STAR / Google XYZ 真实依据、统计口径和待核对问题..."
                onChange={(e) => {
                  const v = e.target.value;
                  setEvidence(v);
                  scheduleAutoSave(source, v, jd, false);
                }}
              />
            )}

            {docTab === 'jd' && (
              <textarea
                className="source-textarea"
                value={jd}
                placeholder="粘贴目标岗位 JD，便于逐项核对技能关键词和经历相关性..."
                onChange={(e) => {
                  const v = e.target.value;
                  setJd(v);
                  scheduleAutoSave(source, evidence, v, false);
                }}
              />
            )}
          </div>

          <div className="lint-bar">
            <span>
              {lint ? (
                <>
                  {lint.stats.sections} 章节 · {lint.stats.entries} 经历 · {lint.stats.bullets} 要点 ·{' '}
                  {lint.stats.characters} 字符
                </>
              ) : (
                `${source.length} 字符`
              )}
            </span>
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 10 }}>
              {evidenceAudit && evidenceAudit.placeholders.length > 0 && (
                <button
                  className="btn ghost"
                  style={{ height: 22, padding: '0 6px', fontSize: 11.5, color: 'var(--danger)' }}
                  title="点击打开交互式占位符与证据审计面板"
                  onClick={() => setShowEvidenceAuditModal(true)}
                >
                  待确认占位 ({evidenceAudit.placeholders.length})
                </button>
              )}
              {evidenceAudit && evidenceAudit.total_claims > 0 && (
                <button
                  className="btn ghost"
                  style={{
                    height: 22,
                    padding: '0 6px',
                    fontSize: 11.5,
                    color:
                      evidenceAudit.unbacked_claims.length === 0 ? 'var(--ok)' : 'var(--warn)',
                  }}
                  title="点击打开交互式证据核验面板并生成 STAR 核验模板"
                  onClick={() => setShowEvidenceAuditModal(true)}
                >
                  证据核验 {evidenceAudit.backed_claims}/{evidenceAudit.total_claims}
                </button>
              )}
              {lint && !lint.valid ? (
                <span style={{ color: 'var(--danger)' }}>
                  语法错误：{lint.errors[0]?.message}
                </span>
              ) : lint && lint.warnings.length > 0 ? (
                <span style={{ color: 'var(--warn)' }}>
                  Lint 建议 ({lint.warnings.length})：{lint.warnings[0]?.message}
                </span>
              ) : (
                <span style={{ color: 'var(--ok)' }}>Lint 静态检查通过 · ⌘S 保存快照 · ⌘↵ 立即编译</span>
              )}
            </span>
          </div>
        </section>

        <div
          className={`split-resizer ${resizingSplit ? 'dragging' : ''}`}
          role="separator"
          tabIndex={0}
          aria-label="调整编辑区与预览区宽度"
          aria-orientation="vertical"
          aria-valuemin={32}
          aria-valuemax={68}
          aria-valuenow={Math.round(splitRatio * 100)}
          title="拖拽或按 ←/→ 调整编辑区与预览区宽度（双击或 Home 复位 50/50）"
          onMouseDown={() => setResizingSplit(true)}
          onDoubleClick={() => setSplitRatio(DEFAULT_SPLIT_RATIO)}
          onKeyDown={(e) => {
            if (e.key === 'ArrowLeft') {
              e.preventDefault();
              setSplitRatio((r) => clampSplitRatio(r - 0.03));
            } else if (e.key === 'ArrowRight') {
              e.preventDefault();
              setSplitRatio((r) => clampSplitRatio(r + 0.03));
            } else if (e.key === 'Home' || e.key === '0') {
              e.preventDefault();
              setSplitRatio(DEFAULT_SPLIT_RATIO);
            }
          }}
        />

        <PreviewPane
          doctor={doctor}
          previewUrls={previewUrls}
          verification={verification}
          atsReport={atsReport}
          building={building}
          buildError={buildError}
          dirtySinceBuild={dirtySinceBuild}
          onBuild={() => activeResume && void persistAndCompile(source, evidence, jd, true, false)}
          onRunSetup={handleRunSetup}
          settingUp={settingUp}
          onExportPdf={handleExportPdf}
          onExportHtml={handleExportHtml}
          onExportAtsText={handleExportAtsText}
          onExportTex={handleExportTex}
          onExportBundle={handleExportBundle}
          onOpenRedactModal={() => setShowRedactModal(true)}
          onCopyAtsText={() => void handleCopyAtsText()}
          onEditJd={() => setDocTab('jd')}
          onCopyKeyword={(term) => {
            if (!navigator.clipboard) {
              flash('danger', '当前环境不支持自动写入剪贴板');
              return;
            }
            void navigator.clipboard
              .writeText(term)
              .then(() => flash('ok', `已复制：${term.length > 36 ? `${term.slice(0, 36)}…` : term}`))
              .catch(() => flash('danger', '写入剪贴板失败，请手动选中复制'));
          }}
        />
      </main>

      {showNewModal && (
        <NewResumeModal
          templates={templates}
          defaultPaper={preferences.default_paper}
          onClose={() => setShowNewModal(false)}
          onCreate={async (req) => {
            setShowNewModal(false);
            if (!isTauriRuntime()) return;
            try {
              const detail = await desktopApi.createResume(req);
              setResumes(await desktopApi.listResumes());
              await applyActiveResume(detail);
              flash('ok', `已创建简历：${detail.meta.title}`);
              if (doctor?.ready) await runCompile(detail.meta.id);
            } catch (err) {
              flash('danger', err instanceof Error ? err.message : String(err));
            }
          }}
        />
      )}

      {showImportModal && (
        <ImportResumeModal
          templates={templates}
          onClose={() => setShowImportModal(false)}
          onImport={async (req) => {
            if (!isTauriRuntime()) return '当前处于浏览器预览模式，请在桌面端执行导入。';
            await flushPendingSave();
            try {
              const res = await desktopApi.importResume(req);
              setResumes(await desktopApi.listResumes());
              if (res.archived_doc_id) {
                setDocs(await desktopApi.listDocs());
              }
              await applyActiveResume(res.resume);
              if (res.source_kind === 'pdf' || res.source_kind === 'text') {
                setEditMode('markdown');
              }
              const extra = res.warnings.length > 0 ? `（${res.warnings[0]}）` : '';
              flash('ok', `已导入简历：${res.resume.meta.title}${extra}`);
              if (doctor?.ready && res.source_kind !== 'pdf') {
                await runCompile(res.resume.meta.id);
              }
              return null;
            } catch (err) {
              return err instanceof Error ? err.message : String(err);
            }
          }}
        />
      )}

      {showEditMetaModal && activeResume && (
        <EditMetaModal
          meta={activeResume.meta}
          onClose={() => setShowEditMetaModal(false)}
          onSave={(patch) => void handleMetaUpdate(patch, false)}
        />
      )}

      {showQuickSwitcher && (
        <QuickSwitcherModal
          resumes={resumes}
          activeResumeId={activeResume?.meta.id || null}
          onSelectResume={(id) => void handleSelectResume(id)}
          onNewResume={() => setShowNewModal(true)}
          onImportResume={() => setShowImportModal(true)}
          onSnapshot={() => void handleQuickSnapshot()}
          onClose={() => setShowQuickSwitcher(false)}
        />
      )}

      {showSettingsModal && (
        <SettingsModal
          preferences={preferences}
          libraryRoot={libraryRoot}
          onSavePreferences={async (next) => {
            if (!isTauriRuntime()) {
              setPreferences(next);
              return;
            }
            const saved = await desktopApi.updatePreferences(next);
            setPreferences(saved);
            flash('ok', '已保存偏好设置');
          }}
          onBackupLibrary={async (destZip) => {
            await flushPendingSave();
            const rep = await desktopApi.exportFullBackup(destZip);
            flash('ok', `整库已备份（${rep.resume_count} 份简历 · ${rep.doc_count} 份文档）`);
            return `备份完成：${rep.resume_count} 份简历、${rep.doc_count} 份文档（${rep.total_files} 个文件，SHA-256: ${rep.archive_sha256.slice(0, 16)}…）`;
          }}
          onRestoreLibrary={async (zipPath, strategy) => {
            await flushPendingSave();
            const rep = await desktopApi.restoreFullBackup(zipPath, strategy);
            setResumes(await desktopApi.listResumes());
            setDocs(await desktopApi.listDocs());
            flash(
              'ok',
              `已校验并恢复 ${rep.restored_resumes.length + rep.renamed_resumes.length} 份简历`
            );
            return `校验 ${rep.verified_files} 个文件通过：恢复 ${rep.restored_resumes.length}、重命名 ${rep.renamed_resumes.length}、跳过 ${rep.skipped_resumes.length} 份简历；恢复 ${rep.restored_docs} 份文档。`;
          }}
          onClose={() => setShowSettingsModal(false)}
        />
      )}

      {showTemplates && activeResume && (
        <TemplateDrawerModal
          templates={templates}
          selectedId={activeResume.meta.template_id}
          onSelect={(id) => void handleMetaUpdate({ template_id: id })}
          onClose={() => setShowTemplates(false)}
        />
      )}

      {showLogos && (
        <LogoPickerModal
          logos={logos}
          onInsert={(id, sz) => editorRef.current?.insertLogo(id, sz)}
          onInstallCustom={handleInstallCustomLogo}
          onClose={() => setShowLogos(false)}
        />
      )}

      {showLinkModal && (
        <LinkModal
          initialHref={selection.linkHref}
          onApply={(href) => editorRef.current?.setLink(href)}
          onClose={() => setShowLinkModal(false)}
        />
      )}

      {diffModal && activeResume && (
        <DiffModal
          diff={diffModal.diff}
          onRestore={
            diffModal.canRestore
              ? async () => {
                  if (!isTauriRuntime()) return;
                  const restored = await desktopApi.restoreSnapshot(
                    activeResume.meta.id,
                    diffModal.diff.from_ref
                  );
                  setResumes(await desktopApi.listResumes());
                  await applyActiveResume(restored);
                  setDiffModal(null);
                  flash('ok', '已恢复所选历史快照');
                  if (doctor?.ready) await runCompile(restored.meta.id);
                }
              : undefined
          }
          onClose={() => setDiffModal(null)}
        />
      )}

      {tailorBaseMeta && (
        <TailorResumeModal
          baseMeta={tailorBaseMeta}
          onClose={() => setTailorBaseMeta(null)}
          onTailor={async (req) => {
            if (!isTauriRuntime()) return;
            if (activeResume?.meta.id === req.source_id) {
              await flushPendingSave();
            }
            try {
              const detail = await desktopApi.tailorResume(req);
              setResumes(await desktopApi.listResumes());
              await applyActiveResume(detail);
              flash('ok', `已创建岗位定制版：${detail.meta.title}`);
              if (doctor?.ready) await runCompile(detail.meta.id);
            } catch (err) {
              flash('danger', err instanceof Error ? err.message : String(err));
            }
          }}
        />
      )}

      {showEvidenceAuditModal && evidenceAudit && (
        <EvidenceAuditModal
          report={evidenceAudit}
          onInsertStarClaim={(claim) => {
            const next = appendEvidenceBlock(evidence, buildStarClaimTemplate(claim));
            setEvidence(next);
            setDocTab('evidence');
            scheduleAutoSave(source, next, jd, false);
            flash('ok', `已为指标 ${claim.metric} 生成 STAR 证据模板`);
          }}
          onInsertAllUnbacked={(claims) => {
            const unique = dedupeMetricClaims(claims);
            const next = appendEvidenceBlock(evidence, buildBatchStarTemplates(unique));
            setEvidence(next);
            setDocTab('evidence');
            scheduleAutoSave(source, next, jd, false);
            flash('ok', `已批量生成 ${unique.length} 项待补充指标的 STAR 证据模板`);
          }}
          onJumpToSource={(line) => {
            setDocTab('resume');
            setEditMode('markdown');
            const range = lineOffsetRange(source, line);
            window.requestAnimationFrame(() => {
              const el = sourceTextareaRef.current;
              if (!el) return;
              el.focus();
              el.setSelectionRange(range.start, range.end);
            });
          }}
          onOpenEvidenceTab={() => setDocTab('evidence')}
          onClose={() => setShowEvidenceAuditModal(false)}
        />
      )}

      {showRedactModal && activeResume && (
        <RedactExportModal
          resumeId={activeResume.meta.id}
          source={source}
          onCopyRedacted={(text) => {
            if (!navigator.clipboard) {
              flash('danger', '当前环境不支持自动写入剪贴板');
              return;
            }
            void navigator.clipboard
              .writeText(text)
              .then(() => flash('ok', '已复制脱敏简历 Markdown 到剪贴板'))
              .catch(() => flash('danger', '写入剪贴板失败'));
          }}
          onExportRedacted={async (content, destPath) => {
            await desktopApi.exportRedactedMarkdown(content, destPath);
            flash('ok', `脱敏简历副本已导出至 ${destPath}`);
          }}
          onClose={() => setShowRedactModal(false)}
        />
      )}

      {showDoctorModal && doctor && (
        <DoctorDiagnosticsModal
          doctor={doctor}
          libraryRoot={libraryRoot}
          settingUp={settingUp}
          onRunSetup={handleRunSetup}
          onCopyDiagnostics={(md) => {
            if (!navigator.clipboard) {
              flash('danger', '当前环境不支持自动写入剪贴板');
              return;
            }
            void navigator.clipboard
              .writeText(md)
              .then(() => flash('ok', '已复制脱敏后的环境诊断报告（可直接粘贴至 GitHub Issue）'))
              .catch(() => flash('danger', '写入剪贴板失败'));
          }}
          onClose={() => setShowDoctorModal(false)}
        />
      )}

      {docPreviewModal && (
        <DocViewerModal
          preview={docPreviewModal}
          activeResumeTitle={activeResume?.meta.title || null}
          isLinkedToActive={
            !!activeResume && docPreviewModal.doc.linked_resume_ids.includes(activeResume.meta.id)
          }
          onToggleLinkActive={
            activeResume ? () => void handleToggleLinkDoc(docPreviewModal.doc.id) : undefined
          }
          onSaveDocMeta={(patch) => handleSaveDocMeta(docPreviewModal.doc.id, patch)}
          onCopyToJd={(text) => {
            setJd(text);
            setDocTab('jd');
            scheduleAutoSave(source, evidence, text, false);
            flash('ok', '已将文档内容填入当前简历 JD');
          }}
          onAppendEvidence={(citationBlock) => {
            const trimmed = citationBlock.trim();
            if (!trimmed) return;
            const next = `${evidence.trimEnd()}\n\n${trimmed}\n`;
            setEvidence(next);
            setDocTab('evidence');
            scheduleAutoSave(source, next, jd, false);
            flash('ok', '已引用至 STAR 证据台账');
          }}
          onClose={() => setDocPreviewModal(null)}
        />
      )}
    </div>
  );
}
