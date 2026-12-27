import React, { useMemo, useState } from 'react';
import {
  Copy,
  ExternalLink,
  FileArchive,
  FileImage,
  FileText,
  FileUp,
  FolderOpen,
  GitCompare,
  History,
  Link2,
  Plus,
  RotateCcw,
  Search,
  Sparkles,
  Trash2,
  Unlink,
  Upload,
} from 'lucide-react';
import type { LibraryDoc, ResumeMeta, SnapshotMeta } from '../lib/tauri';
import { countLinkedDocs, filterDocs } from '../lib/docsHub';

interface SidebarProps {
  libraryRoot: string;
  resumes: ResumeMeta[];
  activeResumeId: string | null;
  snapshots: SnapshotMeta[];
  docs: LibraryDoc[];
  onSelectResume: (id: string) => void;
  onNewResume: () => void;
  onImportResume: () => void;
  onDuplicateResume: (id: string) => void;
  onTailorResume: (meta: ResumeMeta) => void;
  onCompareWithActive: (otherId: string) => void;
  onDeleteResume: (id: string) => void;
  onCreateSnapshot: (label: string) => void;
  onDiffSnapshot: (snapshotId: string) => void;
  onRestoreSnapshot: (snapshotId: string) => void;
  onImportDocDialog: () => void;
  onDropFiles: (files: FileList) => void;
  onOpenDoc: (docId: string) => void;
  onToggleLinkDoc: (docId: string) => void;
  onDeleteDoc: (docId: string) => void;
  onChangeLibraryDir: () => void;
  onOpenLibraryDir: () => void;
}

const DOC_CATEGORY_LABELS: Record<string, string> = {
  all: '全部资料',
  'original-resume': '原始简历',
  'work-doc': '工作文档',
  jd: '目标 JD',
  asset: '素材/图标',
  other: '其他',
};

const TRIGGER_LABELS: Record<string, string> = {
  manual: '手动里程碑',
  auto: '自动保存',
  pre_restore: '恢复前备份',
  init: '初始版本',
};

function formatDateShort(iso: string): string {
  return iso.replace('T', ' ').replace('Z', '').slice(5, 16);
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function Sidebar({
  libraryRoot,
  resumes,
  activeResumeId,
  snapshots,
  docs,
  onSelectResume,
  onNewResume,
  onImportResume,
  onDuplicateResume,
  onTailorResume,
  onCompareWithActive,
  onDeleteResume,
  onCreateSnapshot,
  onDiffSnapshot,
  onRestoreSnapshot,
  onImportDocDialog,
  onDropFiles,
  onOpenDoc,
  onToggleLinkDoc,
  onDeleteDoc,
  onChangeLibraryDir,
  onOpenLibraryDir,
}: SidebarProps) {
  const [tab, setTab] = useState<'resumes' | 'history' | 'docs'>('resumes');
  const [query, setQuery] = useState('');
  const [snapLabel, setSnapLabel] = useState('');
  const [docCategory, setDocCategory] = useState('all');
  const [docQuery, setDocQuery] = useState('');
  const [onlyLinkedDocs, setOnlyLinkedDocs] = useState(false);
  const [dragging, setDragging] = useState(false);

  const filteredResumes = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return resumes;
    return resumes.filter((r) =>
      `${r.title} ${r.target_role} ${r.company} ${r.template_id} ${r.tags.join(' ')}`
        .toLowerCase()
        .includes(q)
    );
  }, [resumes, query]);

  const activeLinkedDocCount = useMemo(
    () => countLinkedDocs(docs, activeResumeId),
    [docs, activeResumeId]
  );

  const filteredDocs = useMemo(
    () =>
      filterDocs(docs, {
        category: docCategory,
        query: docQuery,
        onlyLinkedToResumeId: onlyLinkedDocs ? activeResumeId : null,
        activeResumeId,
      }),
    [docs, docCategory, docQuery, onlyLinkedDocs, activeResumeId]
  );

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setDragging(false);
    if (e.dataTransfer.files && e.dataTransfer.files.length > 0) {
      onDropFiles(e.dataTransfer.files);
    }
  };

  return (
    <aside className="sidebar">
      <div className="sidebar-tabs" role="tablist">
        <button
          className={`sidebar-tab ${tab === 'resumes' ? 'active' : ''}`}
          onClick={() => setTab('resumes')}
        >
          <FileText size={13} /> 简历库
        </button>
        <button
          className={`sidebar-tab ${tab === 'history' ? 'active' : ''}`}
          onClick={() => setTab('history')}
        >
          <History size={13} /> 版本 ({snapshots.length})
        </button>
        <button
          className={`sidebar-tab ${tab === 'docs' ? 'active' : ''}`}
          onClick={() => setTab('docs')}
        >
          <FileArchive size={13} /> 资料 ({docs.length})
        </button>
      </div>

      {tab === 'resumes' && (
        <div className="sidebar-body">
          <div style={{ display: 'flex', gap: 6 }}>
            <div style={{ position: 'relative', flex: 1 }}>
              <Search
                size={13}
                style={{ position: 'absolute', left: 8, top: 8, color: 'var(--ink-muted)' }}
              />
              <input
                className="input"
                style={{ width: '100%', paddingLeft: 26 }}
                placeholder="筛选简历 / 岗位 / 标签"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            </div>
            <button className="btn" onClick={onImportResume} title="导入已有 .md / .pdf / 旧工作区">
              <FileUp size={13} />
            </button>
            <button className="btn primary" onClick={onNewResume} title="新建简历">
              <Plus size={14} /> 新建
            </button>
          </div>

          {filteredResumes.map((r) => {
            const active = r.id === activeResumeId;
            return (
              <div
                key={r.id}
                className={`card-item ${active ? 'active' : ''}`}
                onClick={() => onSelectResume(r.id)}
              >
                <div className="card-item-head">
                  <div className="card-item-title">{r.title}</div>
                  <div style={{ display: 'flex', gap: 2 }} onClick={(e) => e.stopPropagation()}>
                    {!active && activeResumeId && (
                      <button
                        className="btn ghost icon-only"
                        style={{ width: 24, height: 24 }}
                        title="与当前打开简历对比 Diff"
                        onClick={() => onCompareWithActive(r.id)}
                      >
                        <GitCompare size={12} />
                      </button>
                    )}
                    <button
                      className="btn ghost icon-only"
                      style={{ width: 24, height: 24 }}
                      title="基于此简历定制岗位版（附目标 JD）"
                      onClick={() => onTailorResume(r)}
                    >
                      <Sparkles size={12} />
                    </button>
                    <button
                      className="btn ghost icon-only"
                      style={{ width: 24, height: 24 }}
                      title="复制一份变体"
                      onClick={() => onDuplicateResume(r.id)}
                    >
                      <Copy size={12} />
                    </button>
                    {resumes.length > 1 && (
                      <button
                        className="btn ghost icon-only danger"
                        style={{ width: 24, height: 24 }}
                        title="删除此简历"
                        onClick={() => onDeleteResume(r.id)}
                      >
                        <Trash2 size={12} />
                      </button>
                    )}
                  </div>
                </div>
                {(r.target_role || r.company) && (
                  <div className="card-item-sub">
                    {[r.target_role, r.company].filter(Boolean).join(' · ')}
                  </div>
                )}
                <div className="tag-row">
                  <span className="mini-tag">{r.template_id}</span>
                  <span className="mini-tag">{r.paper.toUpperCase()}</span>
                  <span className="mini-tag">{r.snapshot_count} 版本</span>
                  {countLinkedDocs(docs, r.id) > 0 && (
                    <button
                      type="button"
                      className="mini-tag"
                      style={{
                        border: 'none',
                        cursor: 'pointer',
                        background: 'rgba(37, 99, 235, 0.12)',
                        color: 'var(--accent)',
                      }}
                      title="点击切换到资料页并筛选此简历关联的参考文档"
                      onClick={(e) => {
                        e.stopPropagation();
                        onSelectResume(r.id);
                        setTab('docs');
                        setOnlyLinkedDocs(true);
                      }}
                    >
                      {countLinkedDocs(docs, r.id)} 资料
                    </button>
                  )}
                  {r.last_build_passed === true && (
                    <span className="mini-tag" style={{ background: '#dcfce7', color: '#166534' }}>
                      PDF 已验
                    </span>
                  )}
                  {r.tags.slice(0, 2).map((t) => (
                    <span key={t} className="mini-tag">
                      #{t}
                    </span>
                  ))}
                </div>
                <div className="card-item-sub">更新于 {formatDateShort(r.updated_at)}</div>
              </div>
            );
          })}
          {filteredResumes.length === 0 && (
            <div className="card-item-sub" style={{ textAlign: 'center', padding: 20 }}>
              没有匹配的简历，点击右上角「新建」开始。
            </div>
          )}
        </div>
      )}

      {tab === 'history' && (
        <div className="sidebar-body">
          <div style={{ display: 'flex', gap: 6 }}>
            <input
              className="input"
              style={{ flex: 1 }}
              placeholder="输入里程碑说明，如：投递字节终稿"
              value={snapLabel}
              onChange={(e) => setSnapLabel(e.target.value)}
            />
            <button
              className="btn primary"
              disabled={!activeResumeId}
              onClick={() => {
                onCreateSnapshot(snapLabel.trim() || '手动快照');
                setSnapLabel('');
              }}
            >
              保存
            </button>
          </div>
          {snapshots.map((s) => (
            <div key={s.id} className="card-item" style={{ cursor: 'default' }}>
              <div className="card-item-head">
                <div className="card-item-title">{s.label}</div>
                <span className="mini-tag">{TRIGGER_LABELS[s.trigger] || s.trigger}</span>
              </div>
              <div className="card-item-sub">
                {formatDateShort(s.created_at)} · {s.template_id} · {s.char_count} 字
              </div>
              <div style={{ display: 'flex', gap: 6, marginTop: 4 }}>
                <button
                  className="btn"
                  style={{ height: 24, padding: '0 8px', flex: 1 }}
                  onClick={() => onDiffSnapshot(s.id)}
                >
                  <GitCompare size={12} /> 对比当前
                </button>
                <button
                  className="btn"
                  style={{ height: 24, padding: '0 8px', flex: 1 }}
                  onClick={() => onRestoreSnapshot(s.id)}
                >
                  <RotateCcw size={12} /> 恢复
                </button>
              </div>
            </div>
          ))}
          {snapshots.length === 0 && (
            <div className="card-item-sub" style={{ textAlign: 'center', padding: 20 }}>
              暂无历史快照，每次重要修改可随时打快照对比与回滚。
            </div>
          )}
        </div>
      )}

      {tab === 'docs' && (
        <div className="sidebar-body">
          <div
            className={`dropzone ${dragging ? 'dragging' : ''}`}
            onDragOver={(e) => {
              e.preventDefault();
              setDragging(true);
            }}
            onDragLeave={() => setDragging(false)}
            onDrop={handleDrop}
          >
            <Upload size={16} style={{ marginBottom: 4 }} />
            <div>拖拽原始简历 PDF / 图片 / 工作文档到此处</div>
            <div className="card-item-sub" style={{ marginTop: 2 }}>
              支持 PDF、PNG、JPG、SVG、MD、TXT（仅存本地）
            </div>
            <button
              className="btn"
              style={{ marginTop: 8 }}
              onClick={onImportDocDialog}
            >
              <Plus size={12} /> 选择文件导入
            </button>
          </div>

          <div style={{ position: 'relative' }}>
            <Search
              size={13}
              style={{ position: 'absolute', left: 8, top: 8, color: 'var(--ink-muted)' }}
            />
            <input
              className="input"
              style={{ width: '100%', paddingLeft: 26 }}
              placeholder="筛选资料标题 / 备注 / 标签 / 文件名"
              value={docQuery}
              onChange={(e) => setDocQuery(e.target.value)}
            />
          </div>

          <div style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
            <select
              className="select"
              style={{ flex: 1 }}
              value={docCategory}
              onChange={(e) => setDocCategory(e.target.value)}
            >
              {Object.entries(DOC_CATEGORY_LABELS).map(([k, label]) => (
                <option key={k} value={k}>
                  {label}
                </option>
              ))}
            </select>
            <button
              className={`btn ${onlyLinkedDocs ? 'active' : ''}`}
              style={{ height: 28, padding: '0 8px', fontSize: 11.5, whiteSpace: 'nowrap' }}
              disabled={!activeResumeId}
              title="仅显示已关联到当前打开简历的资料"
              onClick={() => setOnlyLinkedDocs((v) => !v)}
            >
              <Link2 size={12} /> 已关联 ({activeLinkedDocCount})
            </button>
          </div>

          {filteredDocs.map((d) => {
            const linkedToActive = !!activeResumeId && d.linked_resume_ids.includes(activeResumeId);
            return (
              <div key={d.id} className="card-item" onClick={() => onOpenDoc(d.id)}>
                <div className="card-item-head">
                  <div className="card-item-title" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
                    {d.kind === 'image' || d.kind === 'svg' ? (
                      <FileImage size={13} />
                    ) : (
                      <FileText size={13} />
                    )}
                    <span>{d.title}</span>
                  </div>
                  <div style={{ display: 'flex', gap: 2 }} onClick={(e) => e.stopPropagation()}>
                    {activeResumeId && (
                      <button
                        className={`btn ghost icon-only ${linkedToActive ? 'active' : ''}`}
                        style={{ width: 24, height: 24 }}
                        title={linkedToActive ? '取消关联到当前简历' : '关联到当前简历'}
                        onClick={() => onToggleLinkDoc(d.id)}
                      >
                        {linkedToActive ? <Unlink size={12} /> : <Link2 size={12} />}
                      </button>
                    )}
                    <button
                      className="btn ghost icon-only danger"
                      style={{ width: 24, height: 24 }}
                      title="删除文档"
                      onClick={() => onDeleteDoc(d.id)}
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                </div>
                <div className="tag-row">
                  <span className="mini-tag">{DOC_CATEGORY_LABELS[d.category] || d.category}</span>
                  <span className="mini-tag">{d.kind.toUpperCase()}</span>
                  <span className="mini-tag">{formatBytes(d.bytes)}</span>
                  {linkedToActive ? (
                    <span className="mini-tag" style={{ background: 'rgba(37, 99, 235, 0.14)', color: 'var(--accent)' }}>
                      已关联当前
                    </span>
                  ) : d.linked_resume_ids.length > 0 ? (
                    <span className="mini-tag">关联 {d.linked_resume_ids.length} 份简历</span>
                  ) : null}
                  {d.tags.slice(0, 2).map((t) => (
                    <span key={t} className="mini-tag">
                      #{t}
                    </span>
                  ))}
                </div>
                {d.notes && <div className="card-item-sub">{d.notes}</div>}
              </div>
            );
          })}
          {filteredDocs.length === 0 && (
            <div className="card-item-sub" style={{ textAlign: 'center', padding: 14 }}>
              {docs.length === 0
                ? '暂无已导入文档，可导入旧简历 PDF、绩效复盘或目标 JD。'
                : '当前筛选条件下没有匹配资料，可清空关键词或取消“已关联”筛选。'}
            </div>
          )}
        </div>
      )}

      <div className="sidebar-footer">
        <span className="sidebar-path" title={libraryRoot}>
          库目录: {libraryRoot}
        </span>
        <div style={{ display: 'flex', gap: 4 }}>
          <button
            className="btn ghost icon-only"
            style={{ width: 24, height: 24 }}
            title="在系统文件管理器中打开简历库目录"
            onClick={onOpenLibraryDir}
          >
            <ExternalLink size={13} />
          </button>
          <button
            className="btn ghost icon-only"
            style={{ width: 24, height: 24 }}
            title="切换本地简历库目录"
            onClick={onChangeLibraryDir}
          >
            <FolderOpen size={13} />
          </button>
        </div>
      </div>
    </aside>
  );
}
