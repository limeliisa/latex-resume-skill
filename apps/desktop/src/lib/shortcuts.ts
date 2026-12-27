import type { ResumeMeta } from './tauri';

export type ShortcutAction = 'save' | 'snapshot' | 'quick-switch' | 'compile' | 'close-modals';

export interface KeyLikeEvent {
  key: string;
  metaKey?: boolean;
  ctrlKey?: boolean;
  shiftKey?: boolean;
  altKey?: boolean;
  isComposing?: boolean;
}

export function classifyShortcut(event: KeyLikeEvent): ShortcutAction | null {
  if (event.isComposing) return null;
  if (event.key === 'Escape' && !event.metaKey && !event.ctrlKey && !event.altKey) {
    return 'close-modals';
  }
  const mod = Boolean(event.metaKey || event.ctrlKey);
  if (!mod || event.altKey) return null;
  const lower = event.key.toLowerCase();
  if (lower === 's') {
    return event.shiftKey ? 'snapshot' : 'save';
  }
  if (lower === 'k' && !event.shiftKey) {
    return 'quick-switch';
  }
  if (event.key === 'Enter' && !event.shiftKey) {
    return 'compile';
  }
  return null;
}

export function parseTagInput(raw: string): string[] {
  const seen = new Set<string>();
  const result: string[] = [];
  for (const part of raw.split(/[,，]/)) {
    const trimmed = part.trim();
    if (!trimmed) continue;
    const key = trimmed.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    result.push(trimmed);
  }
  return result;
}

export function formatSnapshotLabel(date: Date = new Date()): string {
  const pad = (n: number) => String(n).padStart(2, '0');
  return `里程碑 ${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

export function filterResumesByQuery(resumes: ResumeMeta[], rawQuery: string): ResumeMeta[] {
  const q = rawQuery.trim().toLowerCase();
  if (!q) return resumes;

  const scored: Array<{ item: ResumeMeta; score: number }> = [];
  for (const r of resumes) {
    const title = r.title.toLowerCase();
    const role = r.target_role.toLowerCase();
    const company = r.company.toLowerCase();
    const template = r.template_id.toLowerCase();
    const tags = r.tags.map((t) => t.toLowerCase());

    let score = 0;
    if (title === q) score = 100;
    else if (title.startsWith(q)) score = 80;
    else if (title.includes(q)) score = 60;
    else if (tags.some((t) => t === q)) score = 55;
    else if (role.includes(q) || company.includes(q)) score = 45;
    else if (template.includes(q) || tags.some((t) => t.includes(q))) score = 30;

    if (score > 0) {
      scored.push({ item: r, score });
    }
  }
  scored.sort((a, b) => b.score - a.score || b.item.updated_at.localeCompare(a.item.updated_at));
  return scored.map((s) => s.item);
}
