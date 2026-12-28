import assert from 'node:assert/strict';
import test from 'node:test';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const outDir = mkdtempSync(path.join(tmpdir(), 'lrs-evidence-helpers-test-'));
execFileSync(
  process.platform === 'win32' ? 'npx.cmd' : 'npx',
  [
    'esbuild',
    'src/lib/evidenceHelpers.ts',
    '--bundle',
    '--format=esm',
    `--outfile=${path.join(outDir, 'evidenceHelpers.mjs')}`,
  ],
  { stdio: 'inherit' }
);

const helpers = await import(pathToFileURL(path.join(outDir, 'evidenceHelpers.mjs')).href);

test.after(() => {
  rmSync(outDir, { recursive: true, force: true });
});

test('buildStarClaimTemplate and buildBatchStarTemplates deduplicate by number_key', () => {
  const claims = [
    { line: 12, metric: '45%', number_key: '45', context: '将 P99 延迟降低 45%' },
    { line: 18, metric: '45%', number_key: '45', context: '重复提及 45% 优化' },
    { line: 21, metric: '12k QPS', number_key: '12000', context: '支撑峰值 12k QPS 写入' },
  ];

  const single = helpers.buildStarClaimTemplate(claims[0]);
  assert.match(single, /### \[指标核验：45%\]（第 12 行）/);
  assert.match(single, /统计口径与实测依据/);

  const deduped = helpers.dedupeMetricClaims(claims);
  assert.equal(deduped.length, 2);

  const batch = helpers.buildBatchStarTemplates(claims);
  assert.equal((batch.match(/### \[指标核验：/g) || []).length, 2);
  assert.match(batch, /12k QPS/);

  const sample = '# Name\n- line 2\n- TODO: fix me\n- tail';
  const range = helpers.lineOffsetRange(sample, 3);
  assert.equal(sample.slice(range.start, range.end), '- TODO: fix me');
  const clamped = helpers.lineOffsetRange(sample, 99);
  assert.equal(sample.slice(clamped.start, clamped.end), '- tail');
});

test('appendEvidenceBlock joins cleanly without runaway newlines', () => {
  assert.equal(helpers.appendEvidenceBlock('', '### Block\n- item'), '### Block\n- item\n');
  assert.equal(
    helpers.appendEvidenceBlock('# 证据台账\n\n', '### Block\n- item'),
    '# 证据台账\n\n### Block\n- item\n'
  );
  assert.equal(helpers.appendEvidenceBlock('# 证据台账', '   '), '# 证据台账');
});

test('formatCoverageSummary reports danger on placeholders, ok on full coverage, warn on partial', () => {
  const withPlaceholder = helpers.formatCoverageSummary({
    evidence_provided: true,
    total_claims: 2,
    backed_claims: 2,
    coverage_ratio: 1,
    backed_list: [],
    unbacked_claims: [],
    placeholders: [{ line: 8, marker: 'TODO', context: '- TODO: 补充吞吐量' }],
  });
  assert.equal(withPlaceholder.tone, 'danger');
  assert.match(withPlaceholder.label, /1 处未替换占位符/);

  const partial = helpers.formatCoverageSummary({
    evidence_provided: true,
    total_claims: 4,
    backed_claims: 3,
    coverage_ratio: 0.75,
    backed_list: [],
    unbacked_claims: [{ line: 15, metric: '30%', number_key: '30', context: '降本 30%' }],
    placeholders: [],
  });
  assert.equal(partial.tone, 'warn');
  assert.equal(partial.percent, 75);

  const complete = helpers.formatCoverageSummary({
    evidence_provided: true,
    total_claims: 3,
    backed_claims: 3,
    coverage_ratio: 1,
    backed_list: [],
    unbacked_claims: [],
    placeholders: [],
  });
  assert.equal(complete.tone, 'ok');
  assert.equal(complete.percent, 100);
});
