# Reproducible build and delivery

## 1. Preserve inputs and choose authority

Keep supplied originals and a timestamped snapshot of current source, layout, assets, and PDF before overwriting a draft. Use the repository's ignored `private/` and `output/` directories, or scaffold a fresh workspace via:

```sh
./target/release/latex-resume init --dir private/candidate --lang zh --template classic --paper a4
```

Inspect Git status and ignore rules before staging anything; the public repository contains only fictional examples and reusable machinery.

For the bundled flow, Markdown (`resume.md`) is content authority and `assets/templates/registry.json` is layout authority. Generated `resume.tex` is useful for diagnosis and standalone archiving; make durable edits upstream. For a custom image reconstruction, keep hand-authored `main.tex` authoritative and never run `latex-resume build` over it.

## 2. Prepare dependencies

```sh
./target/release/latex-resume doctor
./target/release/latex-resume setup
```

`doctor` reports structured JSON readiness (TeX engine, static Noto Sans SC fonts, template count, logo count). `setup` installs missing user-local Tectonic and builds static Regular/Bold Noto fonts in pure Rust — zero `.venv`, zero `pip`, zero `PyMuPDF`. See [environment.md](environment.md) for platform fallbacks.

## 3. Lint, evidence audit, JD match, and compile

Run static pre-flight checks first to catch syntax errors, unknown logo IDs, leftover placeholders, unbacked numeric claims against `evidence.md`, and overly dense single-page drafts in milliseconds:

```sh
./target/release/latex-resume lint \
  --source private/candidate/resume.md \
  --evidence private/candidate/evidence.md \
  --template classic
```

When targeting a specific job description, score bilingual keyword coverage and quantified-bullet density offline (pass `--fail-under <score>` for CI gating), export ATS plain text or standalone HTML5, redact PII before sharing, or audit and back up the entire shared library with SHA-256 verification:

```sh
./target/release/latex-resume match --source private/candidate/resume.md --jd private/candidate/jd.md
./target/release/latex-resume export --source private/candidate/resume.md --format html --output output/resume.html
./target/release/latex-resume redact --source private/candidate/resume.md --mask-name --output output/resume-redacted.md
./target/release/latex-resume library tailor --from <base-id> --title "目标岗位定制版" --jd private/candidate/jd.md
./target/release/latex-resume library diff-resumes --left <base-id> --right <tailored-id>
./target/release/latex-resume library check --strict
./target/release/latex-resume library backup --output private/library-backup.zip
```

Then compile, verify, and render page PNGs in one in-process Rust call:

```sh
./target/release/latex-resume build \
  --source skills/latex-resume/assets/templates/example-zh.md \
  --template classic --paper a4 --pages 1 \
  --output output/example-zh
```

Use a dedicated output directory outside the skill and source folders. Compilation runs with `--untrusted` (Tectonic) or `-no-shell-escape` (XeLaTeX) and automatically clears stale outputs from previous runs without touching unrelated files.

## 4. Check content and diagnostics

`latex-resume build` automatically runs the pure-Rust `hayro` verifier and writes `verification.json` + `verification.extracted.txt`. For standalone/custom TeX projects, invoke `verify` directly:

```sh
./target/release/latex-resume verify \
  --pdf output/custom/main.pdf \
  --expected private/custom/expected-text.txt \
  --log output/custom/main.log --pages 1 \
  --report output/custom/verification.json \
  --render output/custom/preview
```

Expected content must always derive from the authoritative source or independent transcription — never reverse-extracted from the candidate PDF. Do not weaken checks to hide missing characters, font substitutions, or overfull boxes.

## 5. Render and inspect every page

`latex-resume build` and `verify --render` rasterize every PDF page to `preview-1.png`, `preview-2.png`, ... in pure Rust (default 120 DPI; configurable via `--dpi`).

Open **every** generated PNG with an image viewer and inspect:
- Header alignment, contact line wrapping, and optional avatar framing
- Section headings, rules/bands/accents, and spacing rhythm
- Entry titles, roles, right-aligned muted dates, and bullet alignment
- Long English/CJK mixed terms, icon baselines, page edges, and whitespace balance

After any layout or content adjustment, rebuild, re-verify, and re-inspect the final PNGs.

## 6. Deliver the editable result

Return clickable paths to the PDF, all rendered page PNGs, authoritative source (`resume.md` or `main.tex`), generated `resume.tex`, and `verification.json`. Report separately:
1. **Mechanical checks** (character counts, page count, warnings, bounds)
2. **Visual inspection** (which final pages were actually opened and reviewed)
3. **Factual status** (evidence basis and open questions awaiting user input)

## Related reading

- [Migration source notes (2026-10-18)](../../../docs/migration-source-notes-20261018.md): origin of the content-authority, no-hand-edited-TeX, and verify-after-build rules.
