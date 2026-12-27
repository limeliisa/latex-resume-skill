import type { LibraryDoc } from './tauri';

export interface DocFilterOptions {
  category: string;
  query: string;
  onlyLinkedToResumeId: string | null;
  activeResumeId: string | null;
}

/**
 * Filter and sort Personal Docs Hub entries by category, linked resume, and keyword query
 * across title, original filename, notes, tags, and file kind.
 * Docs linked to `activeResumeId` float ahead of unlinked docs within the filtered set.
 */
export function filterDocs(docs: LibraryDoc[], opts: DocFilterOptions): LibraryDoc[] {
  const needle = opts.query.trim().toLowerCase();
  const filtered = docs.filter((d) => {
    if (opts.category !== 'all' && d.category !== opts.category) {
      return false;
    }
    if (opts.onlyLinkedToResumeId && !d.linked_resume_ids.includes(opts.onlyLinkedToResumeId)) {
      return false;
    }
    if (!needle) return true;
    const hay = `${d.title} ${d.original_name} ${d.notes} ${d.tags.join(' ')} ${d.kind}`.toLowerCase();
    return hay.includes(needle);
  });

  if (!opts.activeResumeId) return filtered;
  const activeId = opts.activeResumeId;
  return [...filtered].sort((a, b) => {
    const aLinked = a.linked_resume_ids.includes(activeId) ? 1 : 0;
    const bLinked = b.linked_resume_ids.includes(activeId) ? 1 : 0;
    if (aLinked !== bLinked) return bLinked - aLinked;
    return b.updated_at.localeCompare(a.updated_at);
  });
}

/**
 * Return a deduplicated copy of `linkedIds` with `resumeId` toggled on or off.
 */
export function toggleResumeLink(linkedIds: string[], resumeId: string): string[] {
  const clean = resumeId.trim();
  if (!clean) return [...linkedIds];
  if (linkedIds.includes(clean)) {
    return linkedIds.filter((id) => id !== clean);
  }
  return [...linkedIds, clean];
}

/**
 * Count how many docs in the library are currently linked to `resumeId`.
 */
export function countLinkedDocs(docs: LibraryDoc[], resumeId: string | null): number {
  if (!resumeId) return 0;
  return docs.reduce((acc, d) => acc + (d.linked_resume_ids.includes(resumeId) ? 1 : 0), 0);
}

/**
 * Split a text or Markdown work document into concise selectable segments (bullets / paragraphs)
 * so users can cite specific verified facts into `evidence.md` instead of pasting an entire doc.
 */
export function extractDocSegments(text: string, maxSegments = 40): string[] {
  const normalized = text.replace(/\r\n/g, '\n');
  const segments: string[] = [];
  let paragraphLines: string[] = [];

  const flushParagraph = () => {
    if (paragraphLines.length === 0) return;
    const joined = paragraphLines.join(' ').trim();
    paragraphLines = [];
    if (joined.length >= 4) {
      segments.push(joined);
    }
  };

  for (const rawLine of normalized.split('\n')) {
    const line = rawLine.trim();
    if (!line) {
      flushParagraph();
      continue;
    }
    if (/^([-*+]|\d+[.)]|#{1,6})\s+/.test(line)) {
      flushParagraph();
      segments.push(line);
    } else {
      paragraphLines.push(line);
    }
    if (segments.length >= maxSegments) break;
  }
  if (segments.length < maxSegments) {
    flushParagraph();
  }
  return segments.slice(0, maxSegments);
}

/**
 * Format a selected snippet or segment list into a clean Markdown citation block for `evidence.md`.
 */
export function formatCitationMarkdown(docTitle: string, snippet: string): string {
  const cleanSnippet = snippet.trim();
  if (!cleanSnippet) return '';
  return `### 引用资料：${docTitle}\n\n${cleanSnippet}`;
}
