import type { DoctorReport } from './tauri';

export const MIN_SPLIT_RATIO = 0.32;
export const MAX_SPLIT_RATIO = 0.68;
export const DEFAULT_SPLIT_RATIO = 0.5;
export const SPLIT_STORAGE_KEY = 'lrs_split_ratio_v1';

/**
 * Clamp editor-to-preview split ratio to a safe ergonomic band `[0.32, 0.68]`.
 */
export function clampSplitRatio(raw: number): number {
  if (!Number.isFinite(raw)) return DEFAULT_SPLIT_RATIO;
  const bounded = Math.min(MAX_SPLIT_RATIO, Math.max(MIN_SPLIT_RATIO, raw));
  return Math.round(bounded * 1000) / 1000;
}

/**
 * Convert pointer horizontal coordinate during a divider drag into a clamped split ratio
 * relative to the remaining workspace width (excluding the sidebar).
 */
export function computeSplitRatioFromPointer(
  clientX: number,
  containerLeft: number,
  containerWidth: number,
  sidebarWidth: number
): number {
  const available = containerWidth - sidebarWidth;
  if (!Number.isFinite(available) || available <= 0) {
    return DEFAULT_SPLIT_RATIO;
  }
  const offset = clientX - (containerLeft + sidebarWidth);
  return clampSplitRatio(offset / available);
}

/**
 * Redact local OS account names from filesystem paths before copying diagnostic output
 * into public GitHub bug reports.
 */
export function sanitizeLocalPath(rawPath: string): string {
  return rawPath
    .replace(/\/Users\/[^/\s]+/g, '/Users/<user>')
    .replace(/\/home\/[^/\s]+/g, '/home/<user>')
    .replace(/([A-Za-z]:[\\/]+Users[\\/]+)[^\\/\s]+/gi, '$1<user>');
}

/**
 * Format a concise, privacy-safe Markdown environment report suitable for GitHub Issues.
 */
export function formatDiagnosticsReport(
  doctor: DoctorReport,
  libraryRoot: string,
  platformInfo = ''
): string {
  const lines = [
    '### LaTeX Resume Studio Environment Diagnostics',
    `- **App / Core Version**: ${doctor.version}`,
    `- **Runtime**: ${doctor.runtime}`,
    `- **Ready**: ${doctor.ready ? 'yes' : 'no'}`,
    `- **TeX Engine**: ${doctor.engine || 'none'} (${doctor.engine_path ? sanitizeLocalPath(doctor.engine_path) : 'n/a'})`,
    `- **Static Noto Fonts**: ${doctor.fonts_ready ? 'ready' : 'missing'}`,
    `- **Templates / Logos**: ${doctor.templates_count} templates · ${doctor.logos_count} logos`,
    `- **Library Root**: ${sanitizeLocalPath(libraryRoot)}`,
    `- **Skill Dir**: ${sanitizeLocalPath(doctor.skill_dir)}`,
  ];
  if (doctor.missing.length > 0) {
    lines.push(`- **Missing**: ${doctor.missing.join(', ')}`);
  }
  if (platformInfo.trim()) {
    lines.push(`- **Platform**: ${platformInfo.trim()}`);
  }
  return lines.join('\n');
}
