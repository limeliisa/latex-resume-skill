import type { EvidenceAuditReport, MetricClaim } from './tauri';

/**
 * Generate a structured STAR / Google XYZ evidence-ledger template for a single
 * unbacked numeric metric found in `resume.md`.
 */
export function buildStarClaimTemplate(claim: MetricClaim): string {
  const cleanMetric = claim.metric.trim();
  const cleanContext = claim.context.trim();
  return [
    `### [指标核验：${cleanMetric}]（第 ${claim.line} 行）`,
    `- **简历原文**：${cleanContext}`,
    `- **背景与目标 (S/T)**：`,
    `- **本人核心行动 (A)**：`,
    `- **统计口径与实测依据 (R / ${cleanMetric})**：`,
  ].join('\n');
}

/**
 * Deduplicate metric claims sharing the same `number_key`, preserving first occurrence order.
 */
export function dedupeMetricClaims(claims: MetricClaim[]): MetricClaim[] {
  const seen = new Set<string>();
  const unique: MetricClaim[] = [];
  for (const claim of claims) {
    const key = claim.number_key.trim() || `${claim.line}:${claim.metric}`;
    if (seen.has(key)) continue;
    seen.add(key);
    unique.push(claim);
  }
  return unique;
}

/**
 * Generate deduplicated STAR templates for multiple unbacked claims.
 */
export function buildBatchStarTemplates(claims: MetricClaim[]): string {
  return dedupeMetricClaims(claims).map(buildStarClaimTemplate).join('\n\n');
}

/**
 * Compute `[start, end]` character offsets in `text` for a 1-indexed line number so
 * the Markdown source textarea can focus and highlight the exact line cleanly.
 */
export function lineOffsetRange(text: string, lineNumber: number): { start: number; end: number } {
  const lines = text.split('\n');
  const clamped = Math.max(1, Math.min(lines.length, Math.floor(lineNumber)));
  let start = 0;
  for (let i = 0; i < clamped - 1; i++) {
    start += lines[i].length + 1;
  }
  const end = start + (lines[clamped - 1]?.length ?? 0);
  return { start, end };
}

/**
 * Append a new evidence block onto existing `evidence.md` content cleanly,
 * avoiding duplicate leading blank lines and always terminating with `\n`.
 */
export function appendEvidenceBlock(existing: string, block: string): string {
  const cleanBlock = block.trim();
  if (!cleanBlock) return existing;
  const trimmedExisting = existing.trimEnd();
  if (!trimmedExisting) {
    return `${cleanBlock}\n`;
  }
  return `${trimmedExisting}\n\n${cleanBlock}\n`;
}

export interface CoverageSummary {
  percent: number;
  tone: 'ok' | 'warn' | 'danger';
  label: string;
}

/**
 * Summarize an `EvidenceAuditReport` into percentage, semantic tone, and UI badge copy.
 */
export function formatCoverageSummary(report: EvidenceAuditReport): CoverageSummary {
  if (report.placeholders.length > 0) {
    return {
      percent: Math.round(report.coverage_ratio * 100),
      tone: 'danger',
      label: `存在 ${report.placeholders.length} 处未替换占位符`,
    };
  }
  if (report.total_claims === 0) {
    return {
      percent: 100,
      tone: 'ok',
      label: '暂未检测到待核验的量化指标',
    };
  }
  const percent = Math.round(report.coverage_ratio * 100);
  if (report.unbacked_claims.length === 0) {
    return {
      percent: 100,
      tone: 'ok',
      label: `全部 ${report.total_claims} 项量化指标均已在证据台账中记录依据`,
    };
  }
  return {
    percent,
    tone: percent >= 60 ? 'warn' : 'danger',
    label: `已核验 ${report.backed_claims}/${report.total_claims} 项（${percent}%），尚有 ${report.unbacked_claims.length} 项待补充依据`,
  };
}
