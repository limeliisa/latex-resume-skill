import assert from 'node:assert/strict';
import test from 'node:test';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const outDir = mkdtempSync(path.join(tmpdir(), 'lrs-desktop-test-'));
execFileSync(
  process.platform === 'win32' ? 'npx.cmd' : 'npx',
  [
    'esbuild',
    'src/lib/markdownBridge.ts',
    '--bundle',
    '--format=esm',
    `--outfile=${path.join(outDir, 'markdownBridge.mjs')}`,
  ],
  { stdio: 'inherit' }
);

const bridge = await import(pathToFileURL(path.join(outDir, 'markdownBridge.mjs')).href);

test.after(() => {
  rmSync(outDir, { recursive: true, force: true });
});

test('markdownBridge semantic roundtrip preserves headings, entries, bullets, bold, size, links, logos, and avatar', () => {
  const sample = [
    '# 林知遥',
    '![avatar:avatar.png]',
    '杭州 · [作品集](https://example.com/a\\(b\\))',
    '## 工作经历',
    '### 星澜实验室 | 软件工程师 | 2024–2026',
    '- 使用 ![logo:github@14] **Rust** 降低 <size:12>P99</size> 延迟 40\\%。',
    '',
  ].join('\n');
  const doc = bridge.markdownToDocument(sample);
  const back = bridge.documentToMarkdown(doc);
  const doc2 = bridge.markdownToDocument(back);
  assert.deepEqual(doc2, doc);
});

test('markdownBridge rejects malformed markup and unsafe links', () => {
  assert.throws(() => bridge.markdownToDocument('# A\n- **unclosed'));
  assert.throws(() => bridge.markdownToDocument('# A\n### only-two | fields'));
  assert.throws(() => bridge.markdownToDocument('# A\n[x](javascript:alert(1))'));
  assert.throws(() => bridge.markdownToDocument('# A\n![logo:github@99]'));
});

test('layout math matches TeX columnSplit and logoDimensions constraints', () => {
  assert.equal(bridge.columnSplit([10, 80, 50, 20]), 2);
  assert.equal(bridge.columnSplit([10]), null);
  const wide = bridge.logoDimensions(16, 4);
  assert.ok(wide.width <= 3.2 * 16 * bridge.TEX_PT + 1e-6);
  assert.ok(wide.height <= 0.88 * 16 * bridge.TEX_PT + 1e-6);
});
