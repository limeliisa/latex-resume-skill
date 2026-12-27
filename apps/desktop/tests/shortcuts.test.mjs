import assert from 'node:assert/strict';
import test from 'node:test';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const outDir = mkdtempSync(path.join(tmpdir(), 'lrs-shortcuts-test-'));
execFileSync(
  process.platform === 'win32' ? 'npx.cmd' : 'npx',
  [
    'esbuild',
    'src/lib/shortcuts.ts',
    '--bundle',
    '--format=esm',
    `--outfile=${path.join(outDir, 'shortcuts.mjs')}`,
  ],
  { stdio: 'inherit' }
);

const shortcuts = await import(pathToFileURL(path.join(outDir, 'shortcuts.mjs')).href);

test.after(() => {
  rmSync(outDir, { recursive: true, force: true });
});

test('classifyShortcut handles Cmd/Ctrl S, Shift+S, K, Enter, Escape, and ignores IME composing', () => {
  assert.equal(shortcuts.classifyShortcut({ key: 's', metaKey: true }), 'save');
  assert.equal(shortcuts.classifyShortcut({ key: 'S', ctrlKey: true, shiftKey: true }), 'snapshot');
  assert.equal(shortcuts.classifyShortcut({ key: 'k', metaKey: true }), 'quick-switch');
  assert.equal(shortcuts.classifyShortcut({ key: 'Enter', ctrlKey: true }), 'compile');
  assert.equal(shortcuts.classifyShortcut({ key: 'Escape' }), 'close-modals');
  assert.equal(shortcuts.classifyShortcut({ key: 's', metaKey: true, isComposing: true }), null);
  assert.equal(shortcuts.classifyShortcut({ key: 'k', metaKey: true, altKey: true }), null);
  assert.equal(shortcuts.classifyShortcut({ key: 'a', metaKey: true }), null);
});

test('parseTagInput splits English and Chinese commas and deduplicates case-insensitively', () => {
  assert.deepEqual(
    shortcuts.parseTagInput('Rust, backend，rust,  校招 , Backend, '),
    ['Rust', 'backend', '校招']
  );
});

test('filterResumesByQuery prioritizes title prefix matches over tag/role matches', () => {
  const sample = [
    {
      id: 'a',
      title: '通用软件工程师',
      target_role: 'Rust Backend',
      company: 'Example',
      tags: ['rust'],
      lang: 'zh',
      template_id: 'classic',
      paper: 'a4',
      font_size: 10.5,
      pages: 1,
      avatar: null,
      created_at: '2026-12-27T01:00:00Z',
      updated_at: '2026-12-27T02:00:00Z',
      snapshot_count: 1,
      last_build_passed: true,
      last_build_at: null,
    },
    {
      id: 'b',
      title: 'Rust 分布式系统简历',
      target_role: 'Infra',
      company: 'Lab',
      tags: ['systems'],
      lang: 'zh',
      template_id: 'engineering',
      paper: 'a4',
      font_size: 10.5,
      pages: 1,
      avatar: null,
      created_at: '2026-12-27T01:00:00Z',
      updated_at: '2026-12-27T01:30:00Z',
      snapshot_count: 1,
      last_build_passed: true,
      last_build_at: null,
    },
  ];
  const ranked = shortcuts.filterResumesByQuery(sample, 'rust');
  assert.deepEqual(
    ranked.map((r) => r.id),
    ['b', 'a']
  );
});
