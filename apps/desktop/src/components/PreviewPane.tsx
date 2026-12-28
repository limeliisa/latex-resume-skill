import { useEffect, useState } from 'react';
import {
  AlertTriangle,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Copy,
  Download,
  Maximize2,
  Play,
  ShieldCheck,
  Target,
  X,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';
import type { AtsMatchReport, DoctorReport, VerificationReport } from '../lib/tauri';

interface PreviewPaneProps {
  doctor: DoctorReport | null;
  previewUrls: string[];
  verification: VerificationReport | null;
  atsReport: AtsMatchReport | null;
  building: boolean;
  buildError: string | null;
  dirtySinceBuild: boolean;
  onBuild: () => void;
  onRunSetup: () => void;
  settingUp: boolean;
  onExportPdf: () => void;
  onExportHtml: () => void;
  onExportAtsText: () => void;
  onExportTex: () => void;
  onExportBundle: () => void;
  onOpenRedactModal: () => void;
  onCopyAtsText: () => void;
  onEditJd: () => void;
  onCopyKeyword: (term: string) => void;
}

export function PreviewPane({
  doctor,
  previewUrls,
  verification,
  atsReport,
  building,
  buildError,
  dirtySinceBuild,
  onBuild,
  onRunSetup,
  settingUp,
  onExportPdf,
  onExportHtml,
  onExportAtsText,
  onExportTex,
  onExportBundle,
  onOpenRedactModal,
  onCopyAtsText,
  onEditJd,
  onCopyKeyword,
}: PreviewPaneProps) {
  const [rightTab, setRightTab] = useState<'preview' | 'ats'>('preview');
  const [zoom, setZoom] = useState<'fit' | number>('fit');
  const [showReport, setShowReport] = useState(false);
  const [lightboxIndex, setLightboxIndex] = useState<number | null>(null);

  useEffect(() => {
    if (lightboxIndex === null) return;
    if (lightboxIndex >= previewUrls.length) {
      setLightboxIndex(previewUrls.length > 0 ? previewUrls.length - 1 : null);
      return;
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        setLightboxIndex(null);
      } else if (e.key === 'ArrowLeft') {
        setLightboxIndex((i) => (i !== null && i > 0 ? i - 1 : i));
      } else if (e.key === 'ArrowRight') {
        setLightboxIndex((i) => (i !== null && i < previewUrls.length - 1 ? i + 1 : i));
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [lightboxIndex, previewUrls.length]);

  const canExport = !!verification?.passed && !dirtySinceBuild && !building && previewUrls.length > 0;
  const imgWidth = zoom === 'fit' ? '100%' : `${Math.round(595 * zoom)}px`;
  const scoreTone =
    !atsReport
      ? 'neutral'
      : atsReport.overall_score >= 75
        ? 'ok'
        : atsReport.overall_score >= 50
          ? 'warn'
          : 'danger';

  return (
    <section className="preview-pane">
      <div className="pane-header">
        <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
          <div className="doc-tabs" style={{ marginRight: 4 }}>
            <button
              className={`doc-tab ${rightTab === 'preview' ? 'active' : ''}`}
              onClick={() => setRightTab('preview')}
            >
              PDF 预览
            </button>
            <button
              className={`doc-tab ${rightTab === 'ats' ? 'active' : ''}`}
              onClick={() => setRightTab('ats')}
              title="离线双语 JD 关键词与量化密度分析"
            >
              <Target size={12} style={{ marginRight: 3, verticalAlign: '-2px' }} />
              ATS 匹配
              {atsReport && (
                <span className={`ats-inline-badge ${scoreTone}`}>{atsReport.overall_score}</span>
              )}
            </button>
          </div>
          {rightTab === 'preview' && building && (
            <span className="status-pill neutral">排版验证中...</span>
          )}
          {rightTab === 'preview' && !building && verification?.passed && !dirtySinceBuild && (
            <button
              className="status-pill ok"
              style={{ border: 'none', cursor: 'pointer' }}
              onClick={() => setShowReport((v) => !v)}
              title="点击查看 verification.json 详情"
            >
              <CheckCircle2 size={12} /> {verification.actual_characters}/{verification.expected_characters} 字 ·{' '}
              {verification.page_count} 页已验
            </button>
          )}
          {rightTab === 'preview' && !building && dirtySinceBuild && (
            <span className="status-pill warn">草稿已修改，等待重排</span>
          )}
          {rightTab === 'preview' && !building && verification && !verification.passed && (
            <button
              className="status-pill danger"
              style={{ border: 'none', cursor: 'pointer' }}
              onClick={() => setShowReport((v) => !v)}
            >
              <AlertTriangle size={12} /> 校验未通过（查看详情）
            </button>
          )}
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
          {rightTab === 'preview' ? (
            <>
              <button
                className="btn ghost icon-only"
                title="缩小"
                onClick={() =>
                  setZoom((z) => Math.max(0.6, Number(((z === 'fit' ? 1 : z) - 0.15).toFixed(2))))
                }
              >
                <ZoomOut size={14} />
              </button>
              <select
                className="select"
                style={{ height: 26 }}
                value={String(zoom)}
                onChange={(e) => setZoom(e.target.value === 'fit' ? 'fit' : Number(e.target.value))}
              >
                <option value="fit">适应宽度</option>
                <option value="0.75">75%</option>
                <option value="1">100%</option>
                <option value="1.25">125%</option>
                <option value="1.5">150%</option>
              </select>
              <button
                className="btn ghost icon-only"
                title="放大"
                onClick={() =>
                  setZoom((z) => Math.min(1.8, Number(((z === 'fit' ? 1 : z) + 0.15).toFixed(2))))
                }
              >
                <ZoomIn size={14} />
              </button>
              {previewUrls.length > 0 && (
                <button
                  className="btn ghost icon-only"
                  title="全屏灯箱目视检查（支持 ←/→ 翻页、Esc 关闭）"
                  onClick={() => setLightboxIndex(0)}
                >
                  <Maximize2 size={13} />
                </button>
              )}
            </>
          ) : (
            <div style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
              <button
                className="btn"
                style={{ height: 26 }}
                title="复制逻辑阅读顺序的 ATS 纯文本（适合粘贴到网申系统）"
                onClick={onCopyAtsText}
              >
                <Copy size={12} /> 复制 ATS 文本
              </button>
              {atsReport && atsReport.missing_keywords.length > 0 && (
                <button
                  className="btn"
                  style={{ height: 26 }}
                  title="复制全部缺失的高频 JD 关键词"
                  onClick={() =>
                    onCopyKeyword(atsReport.missing_keywords.map((k) => k.term).join('、'))
                  }
                >
                  <Copy size={12} /> 复制缺失词
                </button>
              )}
            </div>
          )}
          <button className="btn" style={{ height: 26 }} onClick={onBuild} disabled={building}>
            <Play size={12} /> 立即编译
          </button>
          <button
            className="btn primary"
            style={{ height: 26 }}
            onClick={onExportPdf}
            disabled={!canExport}
            title={canExport ? '导出经验证的 PDF' : '需当前版本编译验证通过后方可导出'}
          >
            <Download size={12} /> PDF
          </button>
          <select
            className="select"
            style={{ height: 26, fontSize: 11.5 }}
            aria-label="更多导出格式"
            disabled={building}
            value=""
            onChange={(e) => {
              const fmt = e.target.value;
              if (fmt === 'html') onExportHtml();
              else if (fmt === 'txt') onExportAtsText();
              else if (fmt === 'copy-ats') onCopyAtsText();
              else if (fmt === 'tex') onExportTex();
              else if (fmt === 'redact') onOpenRedactModal();
              else if (fmt === 'zip') onExportBundle();
            }}
          >
            <option value="">更多导出…</option>
            <option value="html">独立 HTML (.html)</option>
            <option value="txt">ATS 纯文本 (.txt)</option>
            <option value="copy-ats">复制 ATS 纯文本到剪贴板</option>
            <option value="tex">可编辑 LaTeX (.tex)</option>
            <option value="redact">隐私脱敏副本 (.md)…</option>
            <option value="zip">完整归档 (.zip)</option>
          </select>
        </div>
      </div>

      {showReport && verification && (
        <div
          style={{
            background: 'var(--surface)',
            borderBottom: '1px solid var(--border)',
            padding: '10px 14px',
            fontSize: 12,
            display: 'grid',
            gap: 4,
          }}
        >
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
            <strong style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
              <ShieldCheck size={14} /> 机器验证报告（纯 Rust Hayro 校验）
            </strong>
            <button className="btn ghost" style={{ height: 22 }} onClick={() => setShowReport(false)}>
              收起
            </button>
          </div>
          <div>
            正文匹配：{verification.exact_text_match ? '完全一致' : `存在 ${verification.differences.length} 处差异`}（
            {verification.actual_characters} / {verification.expected_characters} 字符） · 页数：
            {verification.page_count} / {verification.expected_pages} · 越界字形：
            {verification.out_of_page_glyphs.length} · 日志告警：{verification.font_and_overflow_warnings.length}
          </div>
          {verification.font_and_overflow_warnings.length > 0 && (
            <div style={{ color: 'var(--danger)' }}>
              TeX 告警：{verification.font_and_overflow_warnings.slice(0, 3).join(' | ')}
            </div>
          )}
          <div className="card-item-sub">PDF SHA-256: {verification.pdf_sha256.slice(0, 24)}…</div>
        </div>
      )}

      {buildError && (
        <div
          style={{
            background: 'var(--danger-soft)',
            color: 'var(--danger)',
            borderBottom: '1px solid #fecaca',
            padding: '8px 14px',
            fontSize: 12,
          }}
        >
          <strong>编译提示：</strong> {buildError}
        </div>
      )}

      {rightTab === 'ats' ? (
        <div className="ats-panel">
          {!atsReport ? (
            <div className="preview-empty">
              <h4 style={{ margin: '0 0 6px' }}>正在计算离线 ATS 匹配度...</h4>
              <p className="card-item-sub">所有分析均由纯 Rust 内核在本地离线完成。</p>
            </div>
          ) : (
            <>
              <div className="ats-score-card">
                <div className="ats-score-head">
                  <div>
                    <div className="card-item-sub">综合匹配度（离线纯 Rust 分析）</div>
                    <div className="ats-score-value">
                      {atsReport.overall_score}
                      <span>/100</span>
                    </div>
                  </div>
                  <button className="btn" onClick={onEditJd}>
                    {atsReport.jd_provided ? '编辑目标 JD' : '粘贴目标岗位 JD'}
                  </button>
                </div>
                <div className="ats-meter">
                  <div
                    className={`ats-meter-fill ${scoreTone}`}
                    style={{ width: `${atsReport.overall_score}%` }}
                  />
                </div>
                <div className="ats-metrics-grid">
                  <div className="ats-metric">
                    <span>JD 关键词覆盖</span>
                    <strong>
                      {atsReport.jd_provided
                        ? `${atsReport.matched_count}/${atsReport.total_jd_keywords} (${atsReport.keyword_score}%)`
                        : '未提供 JD'}
                    </strong>
                  </div>
                  <div className="ats-metric">
                    <span>量化成果要点</span>
                    <strong>
                      {atsReport.quantified_bullet_count}/{atsReport.bullet_count} (
                      {Math.round(atsReport.quantified_ratio * 100)}%)
                    </strong>
                  </div>
                  <div className="ats-metric">
                    <span>结构与字数</span>
                    <strong>
                      {atsReport.section_count} 章节 · {atsReport.char_count} 字
                    </strong>
                  </div>
                </div>
              </div>

              {atsReport.jd_provided && (
                <>
                  <div className="ats-section">
                    <div className="ats-section-title">
                      缺失高频 JD 关键词（{atsReport.missing_count}）— 点击复制，仅按真实经历补充
                    </div>
                    <div className="ats-chip-grid">
                      {atsReport.missing_keywords.map((kw) => (
                        <button
                          key={kw.canonical}
                          className="ats-chip missing"
                          title={`JD 出现 ${kw.jd_count} 次 · 点击复制`}
                          onClick={() => onCopyKeyword(kw.term)}
                        >
                          <span>{kw.term}</span>
                          {kw.jd_count > 1 && <small>×{kw.jd_count}</small>}
                        </button>
                      ))}
                      {atsReport.missing_keywords.length === 0 && (
                        <span className="card-item-sub">已覆盖全部提取的高频 JD 关键词！</span>
                      )}
                    </div>
                  </div>

                  <div className="ats-section">
                    <div className="ats-section-title">
                      已命中关键词（{atsReport.matched_count}）
                    </div>
                    <div className="ats-chip-grid">
                      {atsReport.matched_keywords.map((kw) => (
                        <span
                          key={kw.canonical}
                          className="ats-chip matched"
                          title={`简历出现 ${kw.resume_count} 次 / JD 出现 ${kw.jd_count} 次`}
                        >
                          <span>{kw.term}</span>
                          <small>×{kw.resume_count}</small>
                        </span>
                      ))}
                    </div>
                  </div>
                </>
              )}

              <div className="ats-section">
                <div className="ats-section-title">优化建议（基于事实，严禁编造）</div>
                <ul className="ats-tips">
                  {atsReport.suggestions.map((tip, idx) => (
                    <li key={idx}>{tip}</li>
                  ))}
                </ul>
              </div>
            </>
          )}
        </div>
      ) : (
        <div className="preview-canvas">
          {doctor && !doctor.ready && previewUrls.length === 0 ? (
            <div className="preview-empty">
              <h4 style={{ margin: '0 0 8px' }}>首次使用需准备本地排版环境</h4>
              <p className="card-item-sub" style={{ marginBottom: 12 }}>
                缺少：{doctor.missing.join('、')}。点击下方按钮将由纯 Rust 内核自动下载校验 Tectonic
                并生成静态 Noto Sans SC 字体（零 Python / 零 .venv）。
              </p>
              <button className="btn primary" onClick={onRunSetup} disabled={settingUp}>
                {settingUp ? '正在自动准备引擎与字体...' : '一键安装本地 TeX 引擎与字体'}
              </button>
            </div>
          ) : previewUrls.length === 0 ? (
            <div className="preview-empty">
              <h4 style={{ margin: '0 0 6px' }}>尚无渲染预览</h4>
              <p className="card-item-sub" style={{ marginBottom: 12 }}>
                编辑简历后会自动调用 LaTeX 排版并用 Rust Hayro 光栅化右侧真实成品页。
              </p>
              <button className="btn primary" onClick={onBuild} disabled={building}>
                {building ? '排版中...' : '立即编译预览'}
              </button>
            </div>
          ) : (
            previewUrls.map((url, idx) => (
              <div
                key={idx}
                className="preview-page-frame clickable"
                style={{ width: imgWidth }}
                title="点击打开全屏高清灯箱目视检查"
                onClick={() => setLightboxIndex(idx)}
              >
                <img src={url} alt={`第 ${idx + 1} 页 PDF 渲染预览`} />
              </div>
            ))
          )}
        </div>
      )}

      {lightboxIndex !== null && previewUrls[lightboxIndex] && (
        <div className="lightbox-backdrop" onClick={() => setLightboxIndex(null)}>
          <div className="lightbox-bar" onClick={(e) => e.stopPropagation()}>
            <button
              className="btn"
              disabled={lightboxIndex === 0}
              onClick={() => setLightboxIndex((i) => (i !== null && i > 0 ? i - 1 : i))}
            >
              <ChevronLeft size={14} /> 上一页
            </button>
            <span>
              第 {lightboxIndex + 1} / {previewUrls.length} 页 · 按 ← / → 切换 · Esc 关闭
            </span>
            <button
              className="btn"
              disabled={lightboxIndex >= previewUrls.length - 1}
              onClick={() =>
                setLightboxIndex((i) => (i !== null && i < previewUrls.length - 1 ? i + 1 : i))
              }
            >
              下一页 <ChevronRight size={14} />
            </button>
            <button className="btn" onClick={() => setLightboxIndex(null)}>
              <X size={14} /> 关闭
            </button>
          </div>
          <div className="lightbox-stage" onClick={(e) => e.stopPropagation()}>
            <img
              src={previewUrls[lightboxIndex]}
              alt={`第 ${lightboxIndex + 1} 页全屏高清预览`}
            />
          </div>
        </div>
      )}
    </section>
  );
}
