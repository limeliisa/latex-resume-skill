import assert from 'node:assert/strict';
import test from 'node:test';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const outDir = mkdtempSync(path.join(tmpdir(), 'lrs-docs-hub-test-'));
execFileSync(
  process.platform === 'win32' ? 'npx.cmd' : 'npx',
  [
    'esbuild',
    'src/lib/docsHub.ts',
    '--bundle',
    '--format=esm',
    `--outfile=${path.join(outDir, 'docsHub.mjs')}`,
  ],
  { stdio: 'inherit' }
);

const docsHub = await import(pathToFileURL(path.join(outDir, 'docsHub.mjs')).href);

test.after(() => {
  rmSync(outDir, { recursive: true, force: true });
});

const sampleDocs = [
  {
    id: 'doc-1',
    title: 'Q4 性能优化复盘',
    category: 'work-doc',
    filename: 'doc-1.md',
    original_name: 'q4-perf.md',
    kind: 'markdown',
    bytes: 512,
    sha256: 'abc',
    tags: ['性能', 'Rust'],
    notes: 'P99 从 120ms 降至 34ms',
    linked_resume_ids: ['resume-b'],
    created_at: '2026-12-27T01:00:00Z',
    updated_at: '2026-12-27T01:00:00Z',
  },
  {
    id: 'doc-2',
    title: '2025 原始简历备份',
    category: 'original-resume',
    filename: 'doc-2.pdf',
    original_name: 'resume-old.pdf',
    kind: 'pdf',
    bytes: 20480,
    sha256: 'def',
    tags: ['归档'],
    notes: '校园招聘原版',
    linked_resume_ids: ['resume-a'],
    created_at: '2026-12-27T02:00:00Z',
    updated_at: '2026-12-27T02:00:00Z',
  },
  {
    id: 'doc-3',
    title: '分布式存储架构师 JD',
    category: 'jd',
    filename: 'doc-3.txt',
    original_name: 'storage-jd.txt',
    kind: 'text',
    bytes: 384,
    sha256: 'ghi',
    tags: ['Rust', 'Raft'],
    notes: '目标岗位说明',
    linked_resume_ids: ['resume-a', 'resume-b'],
    created_at: '2026-12-27T03:00:00Z',
    updated_at: '2026-12-27T03:00:00Z',
  },
];

test('filterDocs filters by query across title/notes/tags, category, and linked resume', () => {
  const byQuery = docsHub.filterDocs(sampleDocs, {
    category: 'all',
    query: 'p99',
    onlyLinkedToResumeId: null,
    activeResumeId: 'resume-a',
  });
  assert.deepEqual(
    byQuery.map((d) => d.id),
    ['doc-1']
  );

  const byTagPrioritized = docsHub.filterDocs(sampleDocs, {
    category: 'all',
    query: 'rust',
    onlyLinkedToResumeId: null,
    activeResumeId: 'resume-a',
  });
  // doc-3 is linked to resume-a so it ranks ahead of doc-1
  assert.deepEqual(
    byTagPrioritized.map((d) => d.id),
    ['doc-3', 'doc-1']
  );

  const linkedOnly = docsHub.filterDocs(sampleDocs, {
    category: 'all',
    query: '',
    onlyLinkedToResumeId: 'resume-a',
    activeResumeId: 'resume-a',
  });
  assert.deepEqual(
    linkedOnly.map((d) => d.id),
    ['doc-3', 'doc-2']
  );
  assert.equal(docsHub.countLinkedDocs(sampleDocs, 'resume-a'), 2);
  assert.equal(docsHub.countLinkedDocs(sampleDocs, 'missing'), 0);
});

test('toggleResumeLink adds and removes resume IDs cleanly', () => {
  const added = docsHub.toggleResumeLink(['resume-a'], 'resume-b');
  assert.deepEqual(added, ['resume-a', 'resume-b']);
  const removed = docsHub.toggleResumeLink(added, 'resume-a');
  assert.deepEqual(removed, ['resume-b']);
});

test('extractDocSegments and formatCitationMarkdown produce clean selectable evidence snippets', () => {
  const raw = [
    '# 2026 复盘',
    '',
    '- 将撮合引擎 P99 延迟从 120ms 降至 34ms（-71.7%）',
    '- 引入零拷贝序列化，CPU 占用降低 28%',
    '',
    '补充说明：所有指标来自生产集群 30 天监控报表。',
  ].join('\n');

  const segs = docsHub.extractDocSegments(raw);
  assert.equal(segs.length, 4);
  assert.equal(segs[0], '# 2026 复盘');
  assert.match(segs[1], /P99/);
  assert.match(segs[3], /30 天监控报表/);

  const cited = docsHub.formatCitationMarkdown('Q4 性能优化复盘', `${segs[1]}\n${segs[2]}`);
  assert.match(cited, /^### 引用资料：Q4 性能优化复盘/);
  assert.match(cited, /零拷贝序列化/);
});
