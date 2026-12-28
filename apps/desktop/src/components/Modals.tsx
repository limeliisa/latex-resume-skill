import { useEffect, useMemo, useState } from 'react';
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
import {
  ArchiveRestore,
  Download,
  FileUp,
  FolderOpen,
  History,
  Link2,
  Plus,
  RotateCcw,
  Search,
  ShieldCheck,
  Unlink,
  X,
} from 'lucide-react';
import {
  desktopApi,
  isTauriRuntime,
  type DesktopPreferences,
  type DiffResult,
  type DocPreview,
  type DoctorReport,
  type EvidenceAuditReport,
  type ImportResumeRequest,
  type LogoApiItem,
  type MetricClaim,
  type RedactionOptions,
  type RedactionReport,
  type ResumeMeta,
  type TemplateApiItem,
} from '../lib/tauri';
import { filterResumesByQuery, parseTagInput } from '../lib/shortcuts';
import { extractDocSegments, formatCitationMarkdown } from '../lib/docsHub';
import { dedupeMetricClaims, formatCoverageSummary } from '../lib/evidenceHelpers';
import { formatDiagnosticsReport, sanitizeLocalPath } from '../lib/workspaceUi';

export function NewResumeModal({
  templates,
  defaultPaper = 'a4',
  onClose,
  onCreate,
}: {
  templates: TemplateApiItem[];
  defaultPaper?: 'a4' | 'letter';
  onClose: () => void;
  onCreate: (req: {
    title: string;
    target_role: string;
    company: string;
    tags: string[];
    lang: string;
    template_id: string;
    paper: string;
  }) => void;
}) {
  const [title, setTitle] = useState('');
  const [role, setRole] = useState('');
  const [company, setCompany] = useState('');
  const [tagsRaw, setTagsRaw] = useState('');
  const [lang, setLang] = useState('zh');
  const [templateId, setTemplateId] = useState(templates[0]?.id || 'classic');
  const [paper, setPaper] = useState<string>(defaultPaper);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card narrow" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>新建简历</h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div className="form-grid">
            <div className="form-field full">
              <label>简历名称 *</label>
              <input
                className="input"
                autoFocus
                placeholder="例如：后端架构师 · 2026 秋招"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
              />
            </div>
            <div className="form-field">
              <label>目标岗位</label>
              <input
                className="input"
                placeholder="Senior Rust / Backend"
                value={role}
                onChange={(e) => setRole(e.target.value)}
              />
            </div>
            <div className="form-field">
              <label>目标公司（可选）</label>
              <input
                className="input"
                placeholder="如：示例科技"
                value={company}
                onChange={(e) => setCompany(e.target.value)}
              />
            </div>
            <div className="form-field">
              <label>起始样例</label>
              <select className="select" value={lang} onChange={(e) => setLang(e.target.value)}>
                <option value="zh">中文示例</option>
                <option value="en">英文示例</option>
                <option value="quant-zh">金融量化中文</option>
                <option value="quant">金融量化英文</option>
                <option value="blank">极简空白骨架</option>
              </select>
            </div>
            <div className="form-field">
              <label>纸张尺寸</label>
              <select className="select" value={paper} onChange={(e) => setPaper(e.target.value)}>
                <option value="a4">A4（国际/国内）</option>
                <option value="letter">US Letter（北美）</option>
              </select>
            </div>
            <div className="form-field full">
              <label>初始模板</label>
              <select
                className="select"
                value={templateId}
                onChange={(e) => setTemplateId(e.target.value)}
              >
                {templates.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name} ({t.id}) · {t.category_label}
                  </option>
                ))}
              </select>
            </div>
            <div className="form-field full">
              <label>标签（逗号分隔）</label>
              <input
                className="input"
                placeholder="rust, backend, 校招"
                value={tagsRaw}
                onChange={(e) => setTagsRaw(e.target.value)}
              />
            </div>
          </div>
        </div>
        <div className="modal-foot">
          <button className="btn" onClick={onClose}>
            取消
          </button>
          <button
            className="btn primary"
            disabled={!title.trim()}
            onClick={() =>
              onCreate({
                title: title.trim(),
                target_role: role.trim(),
                company: company.trim(),
                tags: parseTagInput(tagsRaw),
                lang,
                template_id: templateId,
                paper,
              })
            }
          >
            创建并打开
          </button>
        </div>
      </div>
    </div>
  );
}

function formatFontKind(englishFont: string): string {
  const lower = englishFont.toLowerCase();
  if (lower.includes('serif') || lower.includes('termes') || lower.includes('times') || lower.includes('garamond')) {
    return '衬线';
  }
  return '无衬线';
}

export function TemplateDrawerModal({
  templates,
  selectedId,
  onSelect,
  onClose,
}: {
  templates: TemplateApiItem[];
  selectedId: string;
  onSelect: (id: string) => void;
  onClose: () => void;
}) {
  const [cat, setCat] = useState<'all' | 'finance' | 'academic' | 'general'>('all');
  const [cols, setCols] = useState<'all' | '1' | '2'>('all');
  const [thumbs, setThumbs] = useState<Record<string, string>>({});

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let alive = true;
    (async () => {
      for (const t of templates) {
        if (!alive) return;
        try {
          const url = await desktopApi.getTemplateThumbnail(t.thumbnail);
          if (alive) setThumbs((prev) => ({ ...prev, [t.id]: url }));
        } catch {
          // ignore individual missing preview
        }
      }
    })();
    return () => {
      alive = false;
    };
  }, [templates]);

  const list = templates.filter((t) => {
    if (cat !== 'all' && t.category !== cat) return false;
    if (cols === '1' && t.layout.columns !== 1) return false;
    if (cols === '2' && t.layout.columns !== 2) return false;
    return true;
  });

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>选择 LaTeX 简历模板（{list.length} / {templates.length} 套）</h3>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
            {(
              [
                ['all', '全部'],
                ['finance', '金融量化'],
                ['academic', '学术研究'],
                ['general', '通用工程'],
              ] as const
            ).map(([k, label]) => (
              <button
                key={k}
                className={`btn ${cat === k ? 'active' : ''}`}
                style={{ height: 26 }}
                onClick={() => setCat(k)}
              >
                {label}
              </button>
            ))}
            <select
              className="select"
              style={{ height: 26, fontSize: 11.5 }}
              value={cols}
              onChange={(e) => setCols(e.target.value as 'all' | '1' | '2')}
              aria-label="按栏数筛选模板"
            >
              <option value="all">全部栏数</option>
              <option value="1">仅单栏</option>
              <option value="2">仅双栏</option>
            </select>
            <button className="btn ghost icon-only" onClick={onClose}>
              <X size={15} />
            </button>
          </div>
        </div>
        <div className="modal-body">
          <div className="template-grid">
            {list.map((t) => (
              <div
                key={t.id}
                className={`template-card ${t.id === selectedId ? 'selected' : ''}`}
                onClick={() => {
                  onSelect(t.id);
                  onClose();
                }}
              >
                <div className="template-thumb">
                  {thumbs[t.id] ? (
                    <img src={thumbs[t.id]} alt={t.name} />
                  ) : (
                    <div
                      style={{
                        height: '100%',
                        display: 'grid',
                        placeItems: 'center',
                        color: 'var(--ink-muted)',
                        fontSize: 11,
                      }}
                    >
                      {t.name}
                    </div>
                  )}
                </div>
                <div className="template-meta">
                  <strong style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
                    <span
                      style={{
                        width: 8,
                        height: 8,
                        borderRadius: 99,
                        background: t.layout.accent_color,
                        display: 'inline-block',
                        flexShrink: 0,
                      }}
                      title={`强调色 ${t.layout.accent_color}`}
                    />
                    <span>{t.name}</span>
                  </strong>
                  <span>
                    {t.category_label} · {t.layout.columns === 2 ? '双栏' : '单栏'} ·{' '}
                    {formatFontKind(t.layout.english_font)}
                  </span>
                  {t.description && (
                    <span
                      title={t.description}
                      style={{
                        fontSize: 11,
                        color: 'var(--ink-muted)',
                        overflow: 'hidden',
                        textOverflow: 'ellipsis',
                        whiteSpace: 'nowrap',
                      }}
                    >
                      {t.description}
                    </span>
                  )}
                  <div className="tag-row" style={{ marginTop: 4 }}>
                    <span className="mini-tag" title="姓名标题 / 章节标题字号">
                      {t.layout.name_size}/{t.layout.section_size}pt
                    </span>
                    <span className="mini-tag" title="上下 / 左右页边距">
                      边距 {t.layout.margins.top}/{t.layout.margins.left}mm
                    </span>
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

export function LogoPickerModal({
  logos,
  onInsert,
  onInstallCustom,
  onClose,
}: {
  logos: LogoApiItem[];
  onInsert: (id: string, size: number) => void;
  onInstallCustom: () => void;
  onClose: () => void;
}) {
  const [q, setQ] = useState('');
  const [cat, setCat] = useState<'all' | 'brand' | 'school' | 'custom'>('all');
  const [size, setSize] = useState(14);

  const list = logos.filter((l) => {
    if (cat === 'school' && l.storage !== 'schools' && l.category !== 'school') return false;
    if (cat === 'custom' && !l.custom && l.storage !== 'custom') return false;
    if (
      cat === 'brand' &&
      (l.storage === 'schools' || l.category === 'school' || l.custom || l.storage === 'custom')
    ) {
      return false;
    }
    const needle = q.trim().toLowerCase();
    if (!needle) return true;
    return `${l.id} ${l.name} ${l.english_name || ''} ${l.aliases.join(' ')}`
      .toLowerCase()
      .includes(needle);
  });

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>插入矢量图标（内置品牌 / 校徽 / 自定义 SVG）</h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
            <input
              className="input"
              style={{ flex: 1, minWidth: 180 }}
              autoFocus
              placeholder="搜索图标，如 github / python / 北邮 / 清华"
              value={q}
              onChange={(e) => setQ(e.target.value)}
            />
            <select
              className="select"
              value={cat}
              onChange={(e) => setCat(e.target.value as 'all' | 'brand' | 'school' | 'custom')}
            >
              <option value="all">全部 ({logos.length})</option>
              <option value="brand">品牌 / 技术</option>
              <option value="school">高校校徽</option>
              <option value="custom">自定义 SVG</option>
            </select>
            <label style={{ fontSize: 12, display: 'inline-flex', alignItems: 'center', gap: 4 }}>
              插入尺寸
              <input
                className="input"
                type="number"
                min={8}
                max={48}
                step={0.5}
                style={{ width: 68 }}
                value={size}
                onChange={(e) => setSize(Number(e.target.value) || 14)}
              />
              pt
            </label>
            <button className="btn" onClick={onInstallCustom}>
              <Plus size={12} /> 导入本地 SVG
            </button>
          </div>
          <div className="logo-grid">
            {list.map((l) => (
              <button
                key={l.id}
                className="logo-tile"
                onClick={() => {
                  onInsert(l.id, size);
                  onClose();
                }}
              >
                {l.data_url && <img src={l.data_url} alt={l.name} />}
                <span>{l.name}</span>
              </button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

export function DiffModal({
  diff,
  onRestore,
  onClose,
}: {
  diff: DiffResult;
  onRestore?: () => void;
  onClose: () => void;
}) {
  const [changesOnly, setChangesOnly] = useState(false);
  const identical = diff.insertions === 0 && diff.deletions === 0;
  const visibleLines = changesOnly ? diff.lines.filter((l) => l.kind !== 'equal') : diff.lines;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>
            {onRestore ? '版本差异对比' : '跨简历对比 Diff'} · +{diff.insertions} / -{diff.deletions}
          </h3>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            {!identical && (
              <button
                className={`btn ${changesOnly ? 'active' : ''}`}
                style={{ height: 26 }}
                onClick={() => setChangesOnly((v) => !v)}
              >
                {changesOnly ? '显示全部行' : '仅看变更行'}
              </button>
            )}
            <button className="btn ghost icon-only" onClick={onClose}>
              <X size={15} />
            </button>
          </div>
        </div>
        <div className="modal-body">
          <div className="card-item-sub">
            基线：{diff.from_label} → 目标：{diff.to_label}
          </div>
          {identical && (
            <div
              style={{
                padding: '8px 12px',
                borderRadius: 6,
                background: 'var(--surface-subtle)',
                border: '1px solid var(--border)',
                color: 'var(--ink-secondary)',
                fontSize: 12,
              }}
            >
              两份内容的正文完全一致（+0 / -0）。
            </div>
          )}
          <div className="diff-table">
            {visibleLines.map((line, idx) => (
              <div key={idx} className={`diff-row ${line.kind}`}>
                <span className="diff-num">{line.old_line ?? ''}</span>
                <span className="diff-num">{line.new_line ?? ''}</span>
                <span>{line.kind === 'insert' ? '+' : line.kind === 'delete' ? '-' : ' '}</span>
                <span>{line.text}</span>
              </div>
            ))}
          </div>
        </div>
        <div className="modal-foot">
          <button className="btn" onClick={onClose}>
            关闭
          </button>
          {onRestore && (
            <button className="btn primary" onClick={onRestore}>
              <RotateCcw size={13} /> 恢复到基线快照（自动保留当前备份）
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

export function TailorResumeModal({
  baseMeta,
  onClose,
  onTailor,
}: {
  baseMeta: ResumeMeta;
  onClose: () => void;
  onTailor: (req: {
    source_id: string;
    title: string;
    target_role: string;
    company: string;
    tags: string[];
    jd: string;
  }) => Promise<void>;
}) {
  const [title, setTitle] = useState(`${baseMeta.title} · 岗位定制`);
  const [role, setRole] = useState(baseMeta.target_role);
  const [company, setCompany] = useState('');
  const [tagsRaw, setTagsRaw] = useState('');
  const [jd, setJd] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async () => {
    if (!title.trim() || submitting) return;
    setSubmitting(true);
    setError(null);
    try {
      await onTailor({
        source_id: baseMeta.id,
        title: title.trim(),
        target_role: role.trim(),
        company: company.trim(),
        tags: parseTagInput(tagsRaw),
        jd,
      });
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card narrow" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>基于「{baseMeta.title}」定制岗位版</h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          {error && (
            <div
              style={{
                padding: '8px 12px',
                borderRadius: 6,
                background: 'rgba(185, 28, 28, 0.08)',
                border: '1px solid rgba(185, 28, 28, 0.3)',
                color: 'var(--danger)',
                fontSize: 12,
              }}
            >
              定制失败：{error}
            </div>
          )}
          <div className="form-grid">
            <div className="form-field full">
              <label>新版本名称 *</label>
              <input
                className="input"
                autoFocus
                value={title}
                onChange={(e) => setTitle(e.target.value)}
              />
            </div>
            <div className="form-field">
              <label>目标岗位</label>
              <input
                className="input"
                placeholder="如：分布式系统架构师"
                value={role}
                onChange={(e) => setRole(e.target.value)}
              />
            </div>
            <div className="form-field">
              <label>目标公司</label>
              <input
                className="input"
                placeholder="如：示例科技"
                value={company}
                onChange={(e) => setCompany(e.target.value)}
              />
            </div>
            <div className="form-field full">
              <label>新增标签（自动保留原简历标签）</label>
              <input
                className="input"
                placeholder="秋招, 目标岗"
                value={tagsRaw}
                onChange={(e) => setTagsRaw(e.target.value)}
              />
            </div>
            <div className="form-field full">
              <label>目标岗位 JD（可选，创建后自动计算实时 ATS 匹配度）</label>
              <textarea
                className="input"
                rows={5}
                style={{ resize: 'vertical', fontFamily: 'inherit' }}
                placeholder="粘贴目标岗位 JD 文本..."
                value={jd}
                onChange={(e) => setJd(e.target.value)}
              />
            </div>
          </div>
        </div>
        <div className="modal-foot">
          <button className="btn" onClick={onClose}>
            取消
          </button>
          <button
            className="btn primary"
            disabled={!title.trim() || submitting}
            onClick={() => void submit()}
          >
            {submitting ? '正在克隆定制...' : '创建并打开定制版'}
          </button>
        </div>
      </div>
    </div>
  );
}

export function DocViewerModal({
  preview,
  activeResumeTitle,
  isLinkedToActive,
  onToggleLinkActive,
  onSaveDocMeta,
  onCopyToJd,
  onAppendEvidence,
  onClose,
}: {
  preview: DocPreview;
  activeResumeTitle?: string | null;
  isLinkedToActive?: boolean;
  onToggleLinkActive?: () => void;
  onSaveDocMeta?: (patch: { notes: string; tags: string[] }) => Promise<void>;
  onCopyToJd: (text: string) => void;
  onAppendEvidence: (text: string) => void;
  onClose: () => void;
}) {
  const segments = useMemo(
    () => (preview.text_content ? extractDocSegments(preview.text_content) : []),
    [preview.text_content]
  );
  const [selectedIdx, setSelectedIdx] = useState<number[]>([]);
  const [customSnippet, setCustomSnippet] = useState('');
  const [notesDraft, setNotesDraft] = useState(preview.doc.notes || '');
  const [tagsDraft, setTagsDraft] = useState(preview.doc.tags.join(', '));
  const [savingMeta, setSavingMeta] = useState(false);

  useEffect(() => {
    setSelectedIdx([]);
    setCustomSnippet('');
    setNotesDraft(preview.doc.notes || '');
    setTagsDraft(preview.doc.tags.join(', '));
  }, [preview.doc.id, preview.doc.notes, preview.doc.tags]);

  const metaDirty =
    notesDraft.trim() !== (preview.doc.notes || '').trim() ||
    parseTagInput(tagsDraft).join(',') !== preview.doc.tags.join(',');

  const toggleSegment = (idx: number) => {
    setSelectedIdx((prev) =>
      prev.includes(idx) ? prev.filter((i) => i !== idx) : [...prev, idx].sort((a, b) => a - b)
    );
  };

  const composedSnippet = useMemo(() => {
    const picked = selectedIdx.map((i) => segments[i]).filter(Boolean);
    const parts = [...picked];
    if (customSnippet.trim()) parts.push(customSnippet.trim());
    return parts.join('\n');
  }, [selectedIdx, segments, customSnippet]);

  const handleSaveMeta = async () => {
    if (!onSaveDocMeta || savingMeta) return;
    setSavingMeta(true);
    try {
      await onSaveDocMeta({
        notes: notesDraft.trim(),
        tags: parseTagInput(tagsDraft),
      });
    } finally {
      setSavingMeta(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>
            {preview.doc.title}（{preview.doc.kind.toUpperCase()}）
          </h3>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            {activeResumeTitle && onToggleLinkActive && (
              <button
                className={`btn ${isLinkedToActive ? 'active' : ''}`}
                style={{ height: 26, fontSize: 11.5 }}
                onClick={onToggleLinkActive}
              >
                {isLinkedToActive ? <Unlink size={12} /> : <Link2 size={12} />}
                {isLinkedToActive ? `已关联「${activeResumeTitle}」` : `关联到「${activeResumeTitle}」`}
              </button>
            )}
            <button className="btn ghost icon-only" onClick={onClose}>
              <X size={15} />
            </button>
          </div>
        </div>
        <div className="modal-body">
          <div className="card-item-sub">
            原文件名：{preview.doc.original_name} · SHA-256：{preview.doc.sha256.slice(0, 16)}…
            {preview.page_count ? ` · 共 ${preview.page_count} 页` : ''}
            {preview.doc.linked_resume_ids.length > 0
              ? ` · 已关联 ${preview.doc.linked_resume_ids.length} 份简历`
              : ''}
          </div>
          {onSaveDocMeta && (
            <div
              style={{
                display: 'flex',
                gap: 6,
                flexWrap: 'wrap',
                alignItems: 'center',
                padding: '8px 10px',
                borderRadius: 6,
                border: '1px solid var(--border)',
                background: 'var(--surface-subtle)',
              }}
            >
              <input
                className="input"
                style={{ flex: '1 1 200px', height: 28, fontSize: 12 }}
                placeholder="备注说明（支持侧栏全文搜索）"
                value={notesDraft}
                onChange={(e) => setNotesDraft(e.target.value)}
              />
              <input
                className="input"
                style={{ flex: '1 1 160px', height: 28, fontSize: 12 }}
                placeholder="标签，如：绩效, Rust, 论文"
                value={tagsDraft}
                onChange={(e) => setTagsDraft(e.target.value)}
              />
              <button
                className="btn"
                style={{ height: 28, fontSize: 12 }}
                disabled={!metaDirty || savingMeta}
                onClick={() => void handleSaveMeta()}
              >
                {savingMeta ? '保存中...' : '保存备注/标签'}
              </button>
            </div>
          )}
          {preview.text_content !== null && (
            <>
              <pre
                style={{
                  margin: 0,
                  padding: 14,
                  background: 'var(--surface-subtle)',
                  border: '1px solid var(--border)',
                  borderRadius: 6,
                  whiteSpace: 'pre-wrap',
                  fontSize: 12.5,
                  maxHeight: '32vh',
                  overflow: 'auto',
                }}
              >
                {preview.text_content}
              </pre>
              {segments.length > 0 && (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                  <div className="card-item-sub" style={{ fontWeight: 600, color: 'var(--ink-secondary)' }}>
                    分段精选引用（勾选要点后一键追加至 evidence.md，避免整篇倾倒）：
                  </div>
                  <div
                    style={{
                      maxHeight: '22vh',
                      overflow: 'auto',
                      display: 'flex',
                      flexDirection: 'column',
                      gap: 4,
                      padding: 8,
                      border: '1px solid var(--border)',
                      borderRadius: 6,
                      background: 'var(--surface)',
                    }}
                  >
                    {segments.map((seg, idx) => {
                      const checked = selectedIdx.includes(idx);
                      return (
                        <label
                          key={idx}
                          style={{
                            display: 'flex',
                            gap: 8,
                            alignItems: 'flex-start',
                            fontSize: 12,
                            cursor: 'pointer',
                            padding: '3px 4px',
                            borderRadius: 4,
                            background: checked ? 'rgba(37, 99, 235, 0.08)' : 'transparent',
                          }}
                        >
                          <input
                            type="checkbox"
                            checked={checked}
                            onChange={() => toggleSegment(idx)}
                            style={{ marginTop: 2 }}
                          />
                          <span style={{ lineHeight: 1.45 }}>{seg}</span>
                        </label>
                      );
                    })}
                  </div>
                  <textarea
                    className="input"
                    rows={2}
                    style={{ resize: 'vertical', fontFamily: 'inherit', fontSize: 12 }}
                    placeholder="可选：补充摘录备注或手写提炼句..."
                    value={customSnippet}
                    onChange={(e) => setCustomSnippet(e.target.value)}
                  />
                </div>
              )}
            </>
          )}
          {preview.preview_images.map((url, idx) => (
            <div
              key={idx}
              style={{
                border: '1px solid var(--border)',
                borderRadius: 6,
                overflow: 'hidden',
                background: '#fff',
              }}
            >
              <img src={url} alt={`文档预览第 ${idx + 1} 页`} style={{ width: '100%', display: 'block' }} />
            </div>
          ))}
        </div>
        <div className="modal-foot">
          {preview.text_content && (
            <>
              <button
                className="btn"
                onClick={() => {
                  onCopyToJd(preview.text_content || '');
                  onClose();
                }}
              >
                填入当前简历 JD
              </button>
              <button
                className="btn"
                onClick={() => {
                  onAppendEvidence(formatCitationMarkdown(preview.doc.title, preview.text_content || ''));
                  onClose();
                }}
              >
                全文追加证据台账
              </button>
              {composedSnippet && (
                <button
                  className="btn primary"
                  onClick={() => {
                    onAppendEvidence(formatCitationMarkdown(preview.doc.title, composedSnippet));
                    onClose();
                  }}
                >
                  引用所选摘录 ({selectedIdx.length + (customSnippet.trim() ? 1 : 0)})
                </button>
              )}
            </>
          )}
          <button className={composedSnippet ? 'btn' : 'btn primary'} onClick={onClose}>
            关闭
          </button>
        </div>
      </div>
    </div>
  );
}

export function LinkModal({
  initialHref,
  onApply,
  onClose,
}: {
  initialHref: string;
  onApply: (href: string | null) => void;
  onClose: () => void;
}) {
  const [href, setHref] = useState(initialHref);
  const [err, setErr] = useState('');

  const submit = () => {
    const trimmed = href.trim();
    if (!trimmed) {
      onApply(null);
      onClose();
      return;
    }
    if (!/^(https?:\/\/|mailto:)/i.test(trimmed)) {
      setErr('链接必须以 https://、http:// 或 mailto: 开头');
      return;
    }
    onApply(trimmed);
    onClose();
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card narrow" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>设置超链接</h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div className="form-field">
            <label>目标地址（留空则移除链接）</label>
            <input
              className="input"
              autoFocus
              placeholder="https://github.com/..."
              value={href}
              onChange={(e) => {
                setHref(e.target.value);
                setErr('');
              }}
              onKeyDown={(e) => e.key === 'Enter' && submit()}
            />
          </div>
          {err && <div style={{ color: 'var(--danger)', fontSize: 12 }}>{err}</div>}
        </div>
        <div className="modal-foot">
          {initialHref && (
            <button
              className="btn danger"
              onClick={() => {
                onApply(null);
                onClose();
              }}
            >
              移除链接
            </button>
          )}
          <button className="btn" onClick={onClose}>
            取消
          </button>
          <button className="btn primary" onClick={submit}>
            应用
          </button>
        </div>
      </div>
    </div>
  );
}

export function EditMetaModal({
  meta,
  onClose,
  onSave,
}: {
  meta: ResumeMeta;
  onClose: () => void;
  onSave: (patch: {
    title: string;
    target_role: string;
    company: string;
    tags: string[];
  }) => void;
}) {
  const [title, setTitle] = useState(meta.title);
  const [role, setRole] = useState(meta.target_role);
  const [company, setCompany] = useState(meta.company);
  const [tagsRaw, setTagsRaw] = useState(meta.tags.join(', '));

  const submit = () => {
    if (!title.trim()) return;
    onSave({
      title: title.trim(),
      target_role: role.trim(),
      company: company.trim(),
      tags: parseTagInput(tagsRaw),
    });
    onClose();
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card narrow" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>编辑简历元信息</h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div className="form-grid">
            <div className="form-field full">
              <label>简历名称 *</label>
              <input
                className="input"
                autoFocus
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                onKeyDown={(e) => e.key === 'Enter' && submit()}
              />
            </div>
            <div className="form-field">
              <label>目标岗位</label>
              <input
                className="input"
                placeholder="如：后端工程师 / 量化研究员"
                value={role}
                onChange={(e) => setRole(e.target.value)}
              />
            </div>
            <div className="form-field">
              <label>目标公司</label>
              <input
                className="input"
                placeholder="可选"
                value={company}
                onChange={(e) => setCompany(e.target.value)}
              />
            </div>
            <div className="form-field full">
              <label>标签（逗号分隔，自动去重）</label>
              <input
                className="input"
                placeholder="rust, backend, 秋招"
                value={tagsRaw}
                onChange={(e) => setTagsRaw(e.target.value)}
                onKeyDown={(e) => e.key === 'Enter' && submit()}
              />
            </div>
          </div>
        </div>
        <div className="modal-foot">
          <button className="btn" onClick={onClose}>
            取消
          </button>
          <button className="btn primary" disabled={!title.trim()} onClick={submit}>
            保存信息
          </button>
        </div>
      </div>
    </div>
  );
}

export function QuickSwitcherModal({
  resumes,
  activeResumeId,
  onSelectResume,
  onNewResume,
  onImportResume,
  onSnapshot,
  onClose,
}: {
  resumes: ResumeMeta[];
  activeResumeId: string | null;
  onSelectResume: (id: string) => void;
  onNewResume: () => void;
  onImportResume: () => void;
  onSnapshot: () => void;
  onClose: () => void;
}) {
  const [query, setQuery] = useState('');
  const [cursor, setCursor] = useState(0);

  const items = useMemo(() => filterResumesByQuery(resumes, query), [resumes, query]);
  const safeCursor = items.length === 0 ? 0 : Math.min(cursor, items.length - 1);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card narrow" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, flex: 1 }}>
            <Search size={15} style={{ color: 'var(--ink-muted)' }} />
            <input
              className="input"
              style={{ flex: 1, border: 'none', boxShadow: 'none', paddingLeft: 0 }}
              autoFocus
              placeholder="输入简历名称、岗位、公司或标签快速切换..."
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setCursor(0);
              }}
              onKeyDown={(e) => {
                if (e.key === 'ArrowDown') {
                  e.preventDefault();
                  setCursor((c) => (items.length ? (c + 1) % items.length : 0));
                } else if (e.key === 'ArrowUp') {
                  e.preventDefault();
                  setCursor((c) => (items.length ? (c - 1 + items.length) % items.length : 0));
                } else if (e.key === 'Enter' && items[safeCursor]) {
                  e.preventDefault();
                  onSelectResume(items[safeCursor].id);
                  onClose();
                } else if (e.key === 'Escape') {
                  e.preventDefault();
                  onClose();
                }
              }}
            />
          </div>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>

        <div className="modal-body" style={{ paddingTop: 8 }}>
          <div className="quick-switcher-list">
            {items.map((r, idx) => (
              <button
                key={r.id}
                className={`quick-switcher-item ${idx === safeCursor ? 'focused' : ''} ${
                  r.id === activeResumeId ? 'current' : ''
                }`}
                onMouseEnter={() => setCursor(idx)}
                onClick={() => {
                  onSelectResume(r.id);
                  onClose();
                }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8 }}>
                  <strong>{r.title}</strong>
                  <span className="mini-tag">
                    {r.template_id} · {r.paper.toUpperCase()}
                  </span>
                </div>
                <div className="card-item-sub">
                  {[r.target_role, r.company].filter(Boolean).join(' · ') || '通用简历'}
                  {r.tags.length > 0 ? ` · #${r.tags.join(' #')}` : ''}
                </div>
              </button>
            ))}
            {items.length === 0 && (
              <div className="card-item-sub" style={{ textAlign: 'center', padding: 16 }}>
                未找到匹配的简历
              </div>
            )}
          </div>
        </div>

        <div className="modal-foot" style={{ justifyContent: 'space-between' }}>
          <div style={{ display: 'flex', gap: 6 }}>
            <button
              className="btn"
              onClick={() => {
                onClose();
                onNewResume();
              }}
            >
              <Plus size={13} /> 新建简历
            </button>
            <button
              className="btn"
              onClick={() => {
                onClose();
                onImportResume();
              }}
            >
              <FileUp size={13} /> 导入简历
            </button>
            <button
              className="btn"
              disabled={!activeResumeId}
              onClick={() => {
                onClose();
                onSnapshot();
              }}
            >
              <History size={13} /> 立即快照 (⇧⌘S)
            </button>
          </div>
          <span className="kbd-hint">↑↓ 选择 · Enter 打开 · Esc 关闭</span>
        </div>
      </div>
    </div>
  );
}

export function ImportResumeModal({
  templates,
  onClose,
  onImport,
}: {
  templates: TemplateApiItem[];
  onClose: () => void;
  onImport: (req: ImportResumeRequest) => Promise<string | null>;
}) {
  const [sourcePath, setSourcePath] = useState('');
  const [title, setTitle] = useState('');
  const [role, setRole] = useState('');
  const [company, setCompany] = useState('');
  const [tagsRaw, setTagsRaw] = useState('');
  const [templateId, setTemplateId] = useState('');
  const [paper, setPaper] = useState('');
  const [archiveOriginal, setArchiveOriginal] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const pickFile = async () => {
    if (!isTauriRuntime()) return;
    const picked = await openDialog({
      multiple: false,
      filters: [{ name: '已有简历 (.md / .pdf / .txt)', extensions: ['md', 'markdown', 'pdf', 'txt'] }],
    });
    if (picked && !Array.isArray(picked)) {
      setSourcePath(picked);
      setErrorMsg(null);
    }
  };

  const pickFolder = async () => {
    if (!isTauriRuntime()) return;
    const picked = await openDialog({ directory: true, multiple: false });
    if (picked && !Array.isArray(picked)) {
      setSourcePath(picked);
      setErrorMsg(null);
    }
  };

  const handleSubmit = async () => {
    if (!sourcePath.trim() || submitting) return;
    setSubmitting(true);
    setErrorMsg(null);
    try {
      const err = await onImport({
        source_path: sourcePath.trim(),
        title: title.trim() || null,
        target_role: role.trim(),
        company: company.trim(),
        tags: parseTagInput(tagsRaw),
        template_id: templateId || null,
        paper: paper || null,
        archive_original: archiveOriginal,
      });
      if (err) {
        setErrorMsg(err);
      } else {
        onClose();
      }
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card narrow" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>导入已有简历 / PDF / 旧工作区</h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div className="form-grid">
            <div className="form-field full">
              <label>选择导入来源 *</label>
              <div style={{ display: 'flex', gap: 6 }}>
                <button className="btn" style={{ flex: 1 }} onClick={() => void pickFile()}>
                  <FileUp size={13} /> 选择 .md / .pdf / .txt 文件
                </button>
                <button className="btn" style={{ flex: 1 }} onClick={() => void pickFolder()}>
                  <FolderOpen size={13} /> 选择旧版工作区目录
                </button>
              </div>
              <input
                className="input"
                style={{ marginTop: 6 }}
                placeholder="已选路径（或手动粘贴本机绝对路径）"
                value={sourcePath}
                onChange={(e) => setSourcePath(e.target.value)}
              />
            </div>

            <div className="form-field full">
              <label>自定义简历名称（留空则自动从标题或文件名识别）</label>
              <input
                className="input"
                placeholder="例如：旧版简历迁移 · 2026"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
              />
            </div>

            <div className="form-field">
              <label>目标岗位（可选）</label>
              <input
                className="input"
                placeholder="Senior Software Engineer"
                value={role}
                onChange={(e) => setRole(e.target.value)}
              />
            </div>
            <div className="form-field">
              <label>目标公司（可选）</label>
              <input
                className="input"
                placeholder="可选"
                value={company}
                onChange={(e) => setCompany(e.target.value)}
              />
            </div>

            <div className="form-field">
              <label>目标模板</label>
              <select
                className="select"
                value={templateId}
                onChange={(e) => setTemplateId(e.target.value)}
              >
                <option value="">自动（保留旧工作区设置或经典单栏）</option>
                {templates.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name} ({t.id})
                  </option>
                ))}
              </select>
            </div>
            <div className="form-field">
              <label>纸张尺寸</label>
              <select className="select" value={paper} onChange={(e) => setPaper(e.target.value)}>
                <option value="">自动（保留旧设置或 A4）</option>
                <option value="a4">A4</option>
                <option value="letter">US Letter</option>
              </select>
            </div>

            <div className="form-field full">
              <label>标签（逗号分隔）</label>
              <input
                className="input"
                placeholder="migrated, 原始简历"
                value={tagsRaw}
                onChange={(e) => setTagsRaw(e.target.value)}
              />
            </div>

            <div className="form-field full">
              <label
                style={{
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: 6,
                  cursor: 'pointer',
                  fontWeight: 400,
                }}
              >
                <input
                  type="checkbox"
                  checked={archiveOriginal}
                  onChange={(e) => setArchiveOriginal(e.target.checked)}
                />
                导入 PDF 时自动将原文件归档至「资料中心」并与新简历关联
              </label>
            </div>

            {errorMsg && (
              <div
                className="form-field full"
                style={{
                  background: 'var(--danger-soft)',
                  color: 'var(--danger)',
                  padding: '8px 10px',
                  borderRadius: 'var(--radius-sm)',
                  fontSize: 12,
                }}
              >
                {errorMsg}
              </div>
            )}
          </div>
        </div>
        <div className="modal-foot">
          <button className="btn" onClick={onClose}>
            取消
          </button>
          <button
            className="btn primary"
            disabled={!sourcePath.trim() || submitting}
            onClick={() => void handleSubmit()}
          >
            {submitting ? '正在导入...' : '开始导入'}
          </button>
        </div>
      </div>
    </div>
  );
}

export function SettingsModal({
  preferences,
  libraryRoot,
  onSavePreferences,
  onBackupLibrary,
  onRestoreLibrary,
  onClose,
}: {
  preferences: DesktopPreferences;
  libraryRoot: string;
  onSavePreferences: (prefs: DesktopPreferences) => Promise<void>;
  onBackupLibrary: (destZip: string) => Promise<string>;
  onRestoreLibrary: (zipPath: string, strategy: 'skip' | 'rename') => Promise<string>;
  onClose: () => void;
}) {
  const [theme, setTheme] = useState<DesktopPreferences['theme']>(preferences.theme);
  const [autoSaveMs, setAutoSaveMs] = useState<number>(preferences.auto_save_ms);
  const [defaultPaper, setDefaultPaper] = useState<DesktopPreferences['default_paper']>(
    preferences.default_paper
  );
  const [defaultEngine, setDefaultEngine] = useState<DesktopPreferences['default_engine']>(
    preferences.default_engine
  );
  const [restoreStrategy, setRestoreStrategy] = useState<'skip' | 'rename'>('rename');
  const [busy, setBusy] = useState(false);
  const [statusNote, setStatusNote] = useState<string | null>(null);

  const handleSave = async () => {
    setBusy(true);
    try {
      await onSavePreferences({
        theme,
        auto_save_ms: autoSaveMs,
        default_paper: defaultPaper,
        default_engine: defaultEngine,
      });
      onClose();
    } finally {
      setBusy(false);
    }
  };

  const handleBackup = async () => {
    if (!isTauriRuntime() || busy) return;
    const dest = await saveDialog({
      defaultPath: 'latex-resume-library-backup.zip',
      filters: [{ name: 'Verified Backup ZIP', extensions: ['zip'] }],
    });
    if (!dest) return;
    setBusy(true);
    setStatusNote(null);
    try {
      const msg = await onBackupLibrary(dest);
      setStatusNote(msg);
    } catch (err) {
      setStatusNote(`备份失败：${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleRestore = async () => {
    if (!isTauriRuntime() || busy) return;
    const picked = await openDialog({
      multiple: false,
      filters: [{ name: 'Verified Backup ZIP', extensions: ['zip'] }],
    });
    if (!picked || Array.isArray(picked)) return;
    setBusy(true);
    setStatusNote(null);
    try {
      const msg = await onRestoreLibrary(picked, restoreStrategy);
      setStatusNote(msg);
    } catch (err) {
      setStatusNote(`恢复失败：${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card narrow" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>桌面端偏好设置与整库备份</h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body" style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          <div className="form-grid">
            <div className="form-field">
              <label>界面外观主题</label>
              <select
                className="select"
                value={theme}
                onChange={(e) => setTheme(e.target.value as DesktopPreferences['theme'])}
              >
                <option value="system">跟随系统（自动切换）</option>
                <option value="light">浅色模式</option>
                <option value="dark">深色模式（纸张保持白底）</option>
              </select>
            </div>
            <div className="form-field">
              <label>自动保存与重排防抖间隔</label>
              <select
                className="select"
                value={String(autoSaveMs)}
                onChange={(e) => setAutoSaveMs(Number(e.target.value))}
              >
                <option value="400">400 ms（敏捷）</option>
                <option value="650">650 ms（默认平衡）</option>
                <option value="1000">1000 ms（省资源）</option>
                <option value="1500">1500 ms（低打扰）</option>
              </select>
            </div>
            <div className="form-field">
              <label>新建简历默认纸张</label>
              <select
                className="select"
                value={defaultPaper}
                onChange={(e) =>
                  setDefaultPaper(e.target.value as DesktopPreferences['default_paper'])
                }
              >
                <option value="a4">A4（国际/国内）</option>
                <option value="letter">US Letter（北美）</option>
              </select>
            </div>
            <div className="form-field">
              <label>LaTeX 编译引擎偏好</label>
              <select
                className="select"
                value={defaultEngine}
                onChange={(e) =>
                  setDefaultEngine(e.target.value as DesktopPreferences['default_engine'])
                }
              >
                <option value="auto">自动探测（优先便携 Tectonic）</option>
                <option value="tectonic">Tectonic</option>
                <option value="xelatex">XeLaTeX</option>
              </select>
            </div>
          </div>

          <div
            style={{
              borderTop: '1px solid var(--border)',
              paddingTop: 12,
              display: 'flex',
              flexDirection: 'column',
              gap: 8,
            }}
          >
            <strong style={{ fontSize: 12.5, display: 'inline-flex', alignItems: 'center', gap: 5 }}>
              <ShieldCheck size={14} /> 简历库整库 SHA-256 校验备份与恢复
            </strong>
            <div className="card-item-sub">当前库目录：{libraryRoot}</div>
            <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
              <button className="btn" disabled={busy} onClick={() => void handleBackup()}>
                <Download size={13} /> 导出整库 ZIP 备份
              </button>
              <select
                className="select"
                value={restoreStrategy}
                onChange={(e) => setRestoreStrategy(e.target.value as 'skip' | 'rename')}
                title="遇到同名简历 ID 时的冲突策略"
              >
                <option value="rename">冲突时重命名保留双方</option>
                <option value="skip">冲突时跳过已有简历</option>
              </select>
              <button className="btn" disabled={busy} onClick={() => void handleRestore()}>
                <ArchiveRestore size={13} /> 从备份恢复
              </button>
            </div>
            {statusNote && (
              <div
                style={{
                  background: 'var(--surface-subtle)',
                  border: '1px solid var(--border)',
                  borderRadius: 'var(--radius-sm)',
                  padding: '8px 10px',
                  fontSize: 12,
                }}
              >
                {statusNote}
              </div>
            )}
          </div>
        </div>
        <div className="modal-foot">
          <button className="btn" onClick={onClose}>
            取消
          </button>
          <button className="btn primary" disabled={busy} onClick={() => void handleSave()}>
            保存偏好设置
          </button>
        </div>
      </div>
    </div>
  );
}

export function EvidenceAuditModal({
  report,
  onInsertStarClaim,
  onInsertAllUnbacked,
  onJumpToSource,
  onOpenEvidenceTab,
  onClose,
}: {
  report: EvidenceAuditReport;
  onInsertStarClaim: (claim: MetricClaim) => void;
  onInsertAllUnbacked: (claims: MetricClaim[]) => void;
  onJumpToSource: (line: number) => void;
  onOpenEvidenceTab: () => void;
  onClose: () => void;
}) {
  const summary = formatCoverageSummary(report);
  const uniqueUnbacked = useMemo(
    () => dedupeMetricClaims(report.unbacked_claims),
    [report.unbacked_claims]
  );

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3 style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
            <ShieldCheck size={16} /> 证据台账核验与占位符审计
          </h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body" style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          <div
            style={{
              padding: '10px 12px',
              borderRadius: 'var(--radius-sm)',
              border: '1px solid var(--border)',
              background: 'var(--surface-subtle)',
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              gap: 10,
              flexWrap: 'wrap',
            }}
          >
            <div>
              <strong
                style={{
                  color:
                    summary.tone === 'ok'
                      ? 'var(--ok)'
                      : summary.tone === 'warn'
                        ? 'var(--warn)'
                        : 'var(--danger)',
                }}
              >
                {summary.label}
              </strong>
              <div className="card-item-sub" style={{ marginTop: 2 }}>
                所有数字与成果须可在面试中复述背景、统计口径与本人贡献（零编造原则）。
              </div>
            </div>
            {uniqueUnbacked.length > 1 && (
              <button
                className="btn primary"
                style={{ height: 28 }}
                onClick={() => {
                  onInsertAllUnbacked(uniqueUnbacked);
                  onClose();
                }}
              >
                <Plus size={13} /> 批量生成 {uniqueUnbacked.length} 项 STAR 模板
              </button>
            )}
          </div>

          {report.placeholders.length > 0 && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <strong style={{ fontSize: 12.5, color: 'var(--danger)' }}>
                待确认占位符（{report.placeholders.length} 处）— 投递前请务必替换或删除
              </strong>
              {report.placeholders.map((p, idx) => (
                <div
                  key={`${p.line}-${p.marker}-${idx}`}
                  className="card-item"
                  style={{ cursor: 'default' }}
                >
                  <div className="card-item-head">
                    <span className="mini-tag" style={{ background: 'var(--danger-soft)', color: 'var(--danger)' }}>
                      L{p.line} · {p.marker}
                    </span>
                    <button
                      className="btn"
                      style={{ height: 24, fontSize: 11.5 }}
                      onClick={() => {
                        onJumpToSource(p.line);
                        onClose();
                      }}
                    >
                      前往源码修改
                    </button>
                  </div>
                  <div className="card-item-sub">{p.context}</div>
                </div>
              ))}
            </div>
          )}

          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            <strong style={{ fontSize: 12.5, color: report.unbacked_claims.length > 0 ? 'var(--warn)' : 'var(--ok)' }}>
              待补充依据的量化指标（{report.unbacked_claims.length}）
            </strong>
            {report.unbacked_claims.length === 0 ? (
              <div className="card-item-sub">当前所有量化指标均已在 STAR 证据台账中找到对应记录。</div>
            ) : (
              report.unbacked_claims.map((claim, idx) => (
                <div
                  key={`${claim.line}-${claim.metric}-${idx}`}
                  className="card-item"
                  style={{ cursor: 'default' }}
                >
                  <div className="card-item-head">
                    <span className="mini-tag" style={{ background: 'var(--warn-soft)', color: 'var(--warn)' }}>
                      L{claim.line} · {claim.metric}
                    </span>
                    <button
                      className="btn"
                      style={{ height: 24, fontSize: 11.5 }}
                      onClick={() => {
                        onInsertStarClaim(claim);
                        onClose();
                      }}
                    >
                      <Plus size={12} /> 生成 STAR 证据条目
                    </button>
                  </div>
                  <div className="card-item-sub">{claim.context}</div>
                </div>
              ))
            )}
          </div>

          {report.backed_list.length > 0 && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              <strong style={{ fontSize: 12.5, color: 'var(--ok)' }}>
                已核验指标（{report.backed_list.length}）
              </strong>
              <div className="tag-row">
                {report.backed_list.map((claim, idx) => (
                  <span
                    key={`${claim.line}-${claim.metric}-${idx}`}
                    className="mini-tag"
                    style={{ background: 'var(--ok-soft)', color: 'var(--ok)' }}
                    title={`L${claim.line}: ${claim.context}`}
                  >
                    ✓ {claim.metric} (L{claim.line})
                  </span>
                ))}
              </div>
            </div>
          )}
        </div>
        <div className="modal-foot">
          <button
            className="btn"
            onClick={() => {
              onOpenEvidenceTab();
              onClose();
            }}
          >
            打开 STAR 证据台账
          </button>
          <button className="btn primary" onClick={onClose}>
            关闭
          </button>
        </div>
      </div>
    </div>
  );
}

export function RedactExportModal({
  resumeId,
  source,
  onCopyRedacted,
  onExportRedacted,
  onClose,
}: {
  resumeId: string;
  source: string;
  onCopyRedacted: (text: string) => void;
  onExportRedacted: (content: string, destPath: string) => Promise<void>;
  onClose: () => void;
}) {
  const [maskName, setMaskName] = useState(true);
  const [maskAvatar, setMaskAvatar] = useState(true);
  const [maskEmails, setMaskEmails] = useState(true);
  const [maskPhones, setMaskPhones] = useState(true);
  const [customRaw, setCustomRaw] = useState('');
  const [report, setReport] = useState<RedactionReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    const opts: RedactionOptions = {
      mask_name: maskName,
      mask_avatar: maskAvatar,
      mask_emails: maskEmails,
      mask_phones: maskPhones,
      custom_terms: parseTagInput(customRaw),
    };
    if (!isTauriRuntime()) {
      setReport({
        redacted_markdown: source,
        name_redacted: false,
        avatar_removed: false,
        emails_redacted: 0,
        phones_redacted: 0,
        custom_redactions: 0,
        total_redactions: 0,
      });
      return;
    }
    void desktopApi.previewRedacted(source, opts).then((res) => {
      if (alive) setReport(res);
    });
    return () => {
      alive = false;
    };
  }, [source, maskName, maskAvatar, maskEmails, maskPhones, customRaw]);

  const handleSave = async () => {
    if (!report || !isTauriRuntime() || busy) return;
    const dest = await saveDialog({
      defaultPath: `${resumeId}-redacted.md`,
      filters: [{ name: 'Redacted Markdown', extensions: ['md'] }],
    });
    if (!dest) return;
    setBusy(true);
    setError(null);
    try {
      await onExportRedacted(report.redacted_markdown, dest);
      onClose();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3 style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
            <ShieldCheck size={16} /> 隐私脱敏副本导出（离线纯 Rust 处理）
          </h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          {error && (
            <div
              style={{
                padding: '8px 12px',
                borderRadius: 6,
                background: 'var(--danger-soft)',
                border: '1px solid rgba(185, 28, 28, 0.3)',
                color: 'var(--danger)',
                fontSize: 12,
              }}
            >
              导出失败：{error}
            </div>
          )}
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 14, fontSize: 12.5 }}>
            <label style={{ display: 'inline-flex', alignItems: 'center', gap: 5, cursor: 'pointer' }}>
              <input type="checkbox" checked={maskName} onChange={(e) => setMaskName(e.target.checked)} />
              隐藏页眉姓名
            </label>
            <label style={{ display: 'inline-flex', alignItems: 'center', gap: 5, cursor: 'pointer' }}>
              <input type="checkbox" checked={maskAvatar} onChange={(e) => setMaskAvatar(e.target.checked)} />
              移除头像引用
            </label>
            <label style={{ display: 'inline-flex', alignItems: 'center', gap: 5, cursor: 'pointer' }}>
              <input type="checkbox" checked={maskEmails} onChange={(e) => setMaskEmails(e.target.checked)} />
              隐藏邮箱
            </label>
            <label style={{ display: 'inline-flex', alignItems: 'center', gap: 5, cursor: 'pointer' }}>
              <input type="checkbox" checked={maskPhones} onChange={(e) => setMaskPhones(e.target.checked)} />
              隐藏手机号
            </label>
          </div>

          <div className="form-field">
            <label>自定义敏感词（逗号分隔，如原公司名、导师姓名、内部项目代号）</label>
            <input
              className="input"
              placeholder="例如：星辰科技, 内部项目X"
              value={customRaw}
              onChange={(e) => setCustomRaw(e.target.value)}
            />
          </div>

          {report && (
            <>
              <div className="tag-row">
                <span className="mini-tag">共脱敏 {report.total_redactions} 处</span>
                <span className="mini-tag">邮箱 {report.emails_redacted}</span>
                <span className="mini-tag">手机 {report.phones_redacted}</span>
                <span className="mini-tag">自定义 {report.custom_redactions}</span>
                {report.name_redacted && <span className="mini-tag">已隐藏姓名</span>}
                {report.avatar_removed && <span className="mini-tag">已移除头像</span>}
              </div>
              <pre
                style={{
                  margin: 0,
                  padding: 12,
                  background: 'var(--surface-subtle)',
                  border: '1px solid var(--border)',
                  borderRadius: 6,
                  whiteSpace: 'pre-wrap',
                  fontSize: 12,
                  maxHeight: '38vh',
                  overflow: 'auto',
                }}
              >
                {report.redacted_markdown}
              </pre>
            </>
          )}
        </div>
        <div className="modal-foot">
          <button className="btn" onClick={onClose}>
            取消
          </button>
          <button
            className="btn"
            disabled={!report}
            onClick={() => report && onCopyRedacted(report.redacted_markdown)}
          >
            复制脱敏文本
          </button>
          <button className="btn primary" disabled={!report || busy} onClick={() => void handleSave()}>
            <Download size={13} /> {busy ? '导出中...' : '导出脱敏 .md'}
          </button>
        </div>
      </div>
    </div>
  );
}

export function DoctorDiagnosticsModal({
  doctor,
  libraryRoot,
  settingUp,
  onRunSetup,
  onCopyDiagnostics,
  onClose,
}: {
  doctor: DoctorReport;
  libraryRoot: string;
  settingUp: boolean;
  onRunSetup: () => void;
  onCopyDiagnostics: (markdown: string) => void;
  onClose: () => void;
}) {
  const diagnosticMarkdown = useMemo(
    () =>
      formatDiagnosticsReport(
        doctor,
        libraryRoot,
        typeof navigator !== 'undefined' ? navigator.platform || navigator.userAgent : ''
      ),
    [doctor, libraryRoot]
  );

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card narrow" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3 style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
            <ShieldCheck size={16} /> 本地排版环境诊断（Doctor）
          </h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <div className="tag-row">
            <span
              className="mini-tag"
              style={{
                background: doctor.ready ? 'var(--ok-soft)' : 'var(--warn-soft)',
                color: doctor.ready ? 'var(--ok)' : 'var(--warn)',
              }}
            >
              {doctor.ready ? '环境就绪' : `缺少 ${doctor.missing.length} 项依赖`}
            </span>
            <span className="mini-tag">v{doctor.version}</span>
            <span className="mini-tag">{doctor.templates_count} 模板</span>
            <span className="mini-tag">{doctor.logos_count} 图标</span>
          </div>

          <div
            style={{
              display: 'grid',
              gap: 6,
              padding: 10,
              borderRadius: 6,
              border: '1px solid var(--border)',
              background: 'var(--surface-subtle)',
              fontSize: 12,
            }}
          >
            <div>
              <strong>运行时：</strong> {doctor.runtime}
            </div>
            <div>
              <strong>TeX 引擎：</strong> {doctor.engine || '未检测到'}
              {doctor.engine_path ? ` (${sanitizeLocalPath(doctor.engine_path)})` : ''}
            </div>
            <div>
              <strong>静态 Noto 字体：</strong> {doctor.fonts_ready ? '已就绪' : '待准备'}
            </div>
            <div>
              <strong>简历库目录：</strong> {sanitizeLocalPath(libraryRoot)}
            </div>
            <div>
              <strong>Skill 资源目录：</strong> {sanitizeLocalPath(doctor.skill_dir)}
            </div>
            {doctor.missing.length > 0 && (
              <div style={{ color: 'var(--danger)' }}>
                <strong>缺失项：</strong> {doctor.missing.join('、')}
              </div>
            )}
          </div>

          <div className="card-item-sub">
            复制诊断报告时已自动将本机路径中的用户名脱敏为 <code>&lt;user&gt;</code>，可直接粘贴至 GitHub Bug Report。
          </div>
        </div>
        <div className="modal-foot">
          {!doctor.ready && (
            <button className="btn" disabled={settingUp} onClick={onRunSetup}>
              {settingUp ? '正在安装...' : '一键安装 Tectonic 与字体'}
            </button>
          )}
          <button className="btn" onClick={() => onCopyDiagnostics(diagnosticMarkdown)}>
            复制脱敏诊断报告
          </button>
          <button className="btn primary" onClick={onClose}>
            关闭
          </button>
        </div>
      </div>
    </div>
  );
}
