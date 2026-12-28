import assert from 'node:assert/strict';
import test from 'node:test';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const outDir = mkdtempSync(path.join(tmpdir(), 'lrs-workspace-ui-test-'));
execFileSync(
  process.platform === 'win32' ? 'npx.cmd' : 'npx',
  [
    'esbuild',
    'src/lib/workspaceUi.ts',
    '--bundle',
    '--format=esm',
    `--outfile=${path.join(outDir, 'workspaceUi.mjs')}`,
  ],
  { stdio: 'inherit' }
);

const ui = await import(pathToFileURL(path.join(outDir, 'workspaceUi.mjs')).href);

test.after(() => {
  rmSync(outDir, { recursive: true, force: true });
});

test('clampSplitRatio and computeSplitRatioFromPointer bound extreme drags safely', () => {
  assert.equal(ui.clampSplitRatio(Number.NaN), 0.5);
  assert.equal(ui.clampSplitRatio(0.05), 0.32);
  assert.equal(ui.clampSplitRatio(0.95), 0.68);
  assert.equal(ui.clampSplitRatio(0.55), 0.55);

  // Container 1272px wide with 272px sidebar -> 1000px split area; pointer at 272 + 600 = 872 => 0.6
  assert.equal(ui.computeSplitRatioFromPointer(872, 0, 1272, 272), 0.6);
  // Dragging far left clamps to 0.32
  assert.equal(ui.computeSplitRatioFromPointer(100, 0, 1272, 272), 0.32);
});

test('sanitizeLocalPath and formatDiagnosticsReport strip macOS, Linux, and Windows usernames', () => {
  assert.equal(
    ui.sanitizeLocalPath('/Users/alice/Documents/resume-lib'),
    '/Users/<user>/Documents/resume-lib'
  );
  assert.equal(
    ui.sanitizeLocalPath('/home/bob/.local/bin/tectonic'),
    '/home/<user>/.local/bin/tectonic'
  );
  assert.equal(
    ui.sanitizeLocalPath('C:\\Users\\charlie\\AppData\\Local\\tectonic.exe'),
    'C:\\Users\\<user>\\AppData\\Local\\tectonic.exe'
  );
  assert.equal(
    ui.sanitizeLocalPath('C:/Users/charlie/AppData/Local/tectonic.exe'),
    'C:/Users/<user>/AppData/Local/tectonic.exe'
  );

  const report = ui.formatDiagnosticsReport(
    {
      ready: true,
      runtime: 'rust-native',
      version: '0.9.0',
      skill_dir: '/Users/alice/Library/Application Support/studio/skills/latex-resume',
      workspace: '/Users/alice/workspace',
      engine: 'tectonic',
      engine_path: '/Users/alice/.local/bin/tectonic',
      fonts_ready: true,
      templates_count: 20,
      logos_count: 43,
      missing: [],
    },
    '/Users/alice/Documents/MyLibrary',
    'macOS ARM64'
  );
  assert.doesNotMatch(report, /alice/);
  assert.match(report, /\/Users\/<user>\/Documents\/MyLibrary/);
  assert.match(report, /20 templates · 43 logos/);
  assert.match(report, /macOS ARM64/);
});
