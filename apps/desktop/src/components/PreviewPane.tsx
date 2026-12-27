import { useState } from 'react';
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  FileArchive,
  Play,
  ShieldCheck,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';
import type { DoctorReport, VerificationReport } from '../lib/tauri';

interface PreviewPaneProps {
  doctor: DoctorReport | null;
  previewUrls: string[];
  verification: VerificationReport | null;
  building: boolean;
  buildError: string | null;
  dirtySinceBuild: boolean;
  onBuild: () => void;
  onRunSetup: () => void;
  settingUp: boolean;
  onExportPdf: () => void;
  onExportBundle: () => void;
}

export function PreviewPane({
  doctor,
  previewUrls,
  verification,
  building,
  buildError,
  dirtySinceBuild,
  onBuild,
  onRunSetup,
  settingUp,
  onExportPdf,
  onExportBundle,
}: PreviewPaneProps) {
  const [zoom, setZoom] = useState<'fit' | number>('fit');
  const [showReport, setShowReport] = useState(false);

  const canExport = !!verification?.passed && !dirtySinceBuild && !building && previewUrls.length > 0;
  const imgWidth = zoom === 'fit' ? '100%' : `${Math.round(595 * zoom)}px`;

  return (
    <section className="preview-pane">
      <div className="pane-header">
        <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
          <strong style={{ fontSize: 12.5 }}>LaTeX PDF 实时预览</strong>
          {building && <span className="status-pill neutral">排版验证中...</span>}
          {!building && verification?.passed && !dirtySinceBuild && (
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
          {!building && dirtySinceBuild && (
            <span className="status-pill warn">草稿已修改，等待重排</span>
          )}
          {!building && verification && !verification.passed && (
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
          <button
            className="btn ghost icon-only"
            title="缩小"
            onClick={() => setZoom((z) => Math.max(0.6, Number(((z === 'fit' ? 1 : z) - 0.15).toFixed(2))))}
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
            onClick={() => setZoom((z) => Math.min(1.8, Number(((z === 'fit' ? 1 : z) + 0.15).toFixed(2))))}
          >
            <ZoomIn size={14} />
          </button>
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
          <button
            className="btn"
            style={{ height: 26 }}
            onClick={onExportBundle}
            disabled={building}
            title="导出含 Markdown / TeX / PDF / 证据台账的完整 ZIP 归档"
          >
            <FileArchive size={12} /> ZIP
          </button>
        </div>
      </div>

      {showReport && verification && (
        <div
          style={{
            background: '#ffffff',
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
              className="preview-page-frame"
              style={{ width: imgWidth }}
            >
              <img src={url} alt={`第 ${idx + 1} 页 PDF 渲染预览`} />
            </div>
          ))
        )}
      </div>
    </section>
  );
}
