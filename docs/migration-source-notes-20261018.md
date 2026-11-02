# Migration source notes (2026-10-18): platform Markdown to self-maintained LaTeX

> Status: historical source notes. The normative procedure is
> [../skills/latex-resume/references/workflow.md](../skills/latex-resume/references/workflow.md).
> This document records where several of its rules came from and preserves the reusable parts that
> the reference does not state. No real person's resume, contact data, or PDF is included here.

## Why this exists

The bundled skill grew out of a real migration: a resume that lived in an online resume editor had to
become a self-maintained, editable LaTeX source with a verified PDF. Four rules survived from that run
and are worth keeping explicit:

1. **Content authority is the exported Markdown, not any PDF.** Hash the original before touching it.
   Do not silently fix dates, numbers, punctuation, or wording during migration.
2. **Generated TeX is not hand-edited.** Fix the generator or the source; otherwise the next run
   silently reverts the fix.
3. **Mechanical text equality plus visual comparison are different checks.** A PDF can contain every
   character and still look wrong; it can also look fine while missing wording.
4. **Publication is a separate action with its own verification.** Download the deployed file again and
   compare hashes; keep the previous version available for rollback.

## Reusable steps not stated in the workflow reference

- **Keep the platform's own export as a reference artifact, unmodified.** Retain its watermark or footer
  as-is. It is evidence of the original layout and a reminder that it is not the deliverable. Never crop
  or strip a reference file's watermark to make it look like your output.
- **Freeze fonts and icon assets once.** Measure the source page's font, colour, margins, and logos,
  then convert marks to vector (PDF/SVG) into a committed assets directory. Routine edits should not
  re-download anything; a rebuild must not depend on a live session or a logged-in browser.
- **Render reference and result at the same scale, side by side.** Compare contact font size, logo
  proportions and baselines, title row widths, list indentation, paragraph spacing, digit/English phrase
  wrapping, and bottom whitespace. LaTeX and browsers break lines differently: report the difference
  instead of claiming pixel-identical reproduction.
- **Use `\mbox{}` sparingly for terms that must not break.** Apply it to specific phrases (product names,
  "Context Engineering", number-plus-unit groups), not as a blanket setting. URLs get TeX escaping only;
  wrapping them in `\mbox` corrupts `\href`.
- **After deployment, re-download and compare hashes.** Check every language entry point, confirm the
  retired URLs behave as intended, and keep a release record with the build ID. A later authorization to
  publish one version is not authorization to rewrite the content.

## Template selection (recorded for traceability)

Selection for a Chinese-language single-column engineering resume, based on each project's own README and
license at the time. None were compiled locally during selection; nothing was copied from them.

| Project | Fit at the time |
|---|---|
| zheyuye/resume-chinese | First choice: Chinese single column, Overleaf/XeLaTeX path documented |
| billryan/resume (zh_CN branch) | Backup choice; older font dependencies |
| hijiangtao/resume | Compact Chinese technical layout reference |
| Z-Patar/resume-zh_CN | Custom colour/title/photo variants |
| RavenLite/CompactChineseLaTeXResume | Dense-content spacing reference |
| forfrt/cn_resume | Light colour accents, date alignment |
| sb2nov/resume | English-submission candidate |
| posquit0/Awesome-CV | Rich hierarchy; Chinese needs real adaptation |
| liantze/AltaCV | Two-column showcase; long paragraphs fit single column better |
| deedy/Deedy-Resume | Better for short entries |
| moderncv/moderncv | For multi-page CV expansion |
| dyweb/awesome-resume-for-chinese | Starting point for broader browsing |
| yamlresume/yamlresume | YAML-managed content, separate from styling |
| OrangeX4/Chinese-Resume-in-Typst | Typst, not LaTeX; compare syntax before committing |

Route comparison at the time: the platform's paid export keeps the look with the least effort; a
self-maintained LaTeX source costs one migration plus font tuning and then stays under your own version
control. Neither route improves content quality by itself.

## Boundaries

- Notes describe one migration on 2026-10-18. Upstream templates and the platform have since changed;
  re-check licenses and current files before using any of them.
- "ATS friendly" labels were not treated as a guarantee for any specific recruiting system.
- Prices, membership terms, and export options observed in a logged-in browser were point-in-time and are
  deliberately not reproduced here.
