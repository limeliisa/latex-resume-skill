import { useEffect, useState } from 'react';
import { Plus, RotateCcw, X } from 'lucide-react';
import {
  desktopApi,
  isTauriRuntime,
  type DiffResult,
  type DocPreview,
  type LogoApiItem,
  type TemplateApiItem,
} from '../lib/tauri';

export function NewResumeModal({
  templates,
  onClose,
  onCreate,
}: {
  templates: TemplateApiItem[];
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
  const [paper, setPaper] = useState('a4');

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
                tags: tagsRaw
                  .split(/[,，]/)
                  .map((s) => s.trim())
                  .filter(Boolean),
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

  const list = templates.filter((t) => cat === 'all' || t.category === cat);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>选择 LaTeX 简历模板（共 {templates.length} 套）</h3>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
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
                  <strong>{t.name}</strong>
                  <span>
                    {t.category_label} · {t.layout.columns === 2 ? '双栏' : '单栏'}
                  </span>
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
  onRestore: () => void;
  onClose: () => void;
}) {
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>
            版本差异对比 · +{diff.insertions} / -{diff.deletions}
          </h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div className="card-item-sub">
            基线：{diff.from_label} → 目标：{diff.to_label}
          </div>
          <div className="diff-table">
            {diff.lines.map((line, idx) => (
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
          <button className="btn primary" onClick={onRestore}>
            <RotateCcw size={13} /> 恢复到基线快照（自动保留当前备份）
          </button>
        </div>
      </div>
    </div>
  );
}

export function DocViewerModal({
  preview,
  onCopyToJd,
  onAppendEvidence,
  onClose,
}: {
  preview: DocPreview;
  onCopyToJd: (text: string) => void;
  onAppendEvidence: (text: string) => void;
  onClose: () => void;
}) {
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <h3>
            {preview.doc.title}（{preview.doc.kind.toUpperCase()}）
          </h3>
          <button className="btn ghost icon-only" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div className="card-item-sub">
            原文件名：{preview.doc.original_name} · SHA-256：{preview.doc.sha256.slice(0, 16)}…
            {preview.page_count ? ` · 共 ${preview.page_count} 页` : ''}
          </div>
          {preview.text_content !== null && (
            <pre
              style={{
                margin: 0,
                padding: 14,
                background: 'var(--surface-subtle)',
                border: '1px solid var(--border)',
                borderRadius: 6,
                whiteSpace: 'pre-wrap',
                fontSize: 12.5,
                maxHeight: '55vh',
                overflow: 'auto',
              }}
            >
              {preview.text_content}
            </pre>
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
                  onAppendEvidence(preview.text_content || '');
                  onClose();
                }}
              >
                追加到证据台账
              </button>
            </>
          )}
          <button className="btn primary" onClick={onClose}>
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
