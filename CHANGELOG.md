# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- 开源社区治理文档：`CONTRIBUTING.md`、`CODE_OF_CONDUCT.md`、`SECURITY.md`、`CHANGELOG.md`。
- GitHub 协作模板与自动化：YAML Issue Forms（Bug / Feature RFC / Template Proposal）、PR 模板、`CODEOWNERS` 与 `dependabot.yml`。

## [0.6.2] - 2026-10-25

### Added
- 已验收的图片简历复刻虚构样例（`examples/image-reconstruction/`），包含独立 `main.tex` / `content.tex`、长文本重排验证与差异记录。
- 跨平台图片复刻回归脚本 `scripts/validate-image-reconstruction.py`。

## [0.6.1] - 2026-10-25

### Changed
- 优化编辑器简约界面与 20 套模板的中英文缩略图预览及全量验证记录。

## [0.6.0] - 2026-10-25

### Added
- 扩展至 20 套内置简历模板（含 8 套金融量化主题与 TeX Gyre Termes 英文衬线支持）。
- 新增头像自适应排版、损坏草稿源码恢复框与更严格的图片复刻工作流。

## [0.5.1] - 2026-10-21

### Fixed
- 对齐可视化编辑器纸张宽度、缩放比例、字体与双栏分界到对应 LaTeX 模板度量。

## [0.5.0] - 2026-10-21

### Added
- 可视化编辑内核升级至 Tiptap 3.32.0，支持局部字号、行内加粗/链接与自定义图标尺寸。
- 随仓库分发 15 所高校矢量校徽（附固定来源 SHA-256、归属与权利边界说明）。

## [0.4.0] - 2026-10-21

### Added
- 新增 `classic` / `minimal` / `two-column` 三套可切换模板及缩略图选择面板。
- 支持本地高校校徽检索与下载器。

## [0.3.0] - 2026-10-21

### Added
- 本地编辑器自动保存与实时 LaTeX 预览链路，支持草稿/设置持久化与版本绑定导出。

### Fixed
- 修复 Windows 平台保存草稿时换行符被转换为 CRLF 导致逐字节校验不一致的问题。

## [0.2.0] - 2026-10-21

### Added
- 本地实时预览 HTTP 服务（含 Host/Origin/令牌校验与超时进程树清理）及 28 个内置品牌 SVG 矢量图标。

## [0.1.0] - 2026-10-21

### Added
- 首个可验证的 LaTeX 简历 Agent Skill，支持中英文 Markdown 编译、全文逐字校验、字形越界检查与逐页 PNG 渲染。

[Unreleased]: https://github.com/passionworkeer/latex-resume-skill/compare/v0.6.2...HEAD
[0.6.2]: https://github.com/passionworkeer/latex-resume-skill/releases/tag/v0.6.2
[0.6.1]: https://github.com/passionworkeer/latex-resume-skill/releases/tag/v0.6.1
[0.6.0]: https://github.com/passionworkeer/latex-resume-skill/releases/tag/v0.6.0
[0.5.1]: https://github.com/passionworkeer/latex-resume-skill/releases/tag/v0.5.1
[0.5.0]: https://github.com/passionworkeer/latex-resume-skill/releases/tag/v0.5.0
[0.4.0]: https://github.com/passionworkeer/latex-resume-skill/releases/tag/v0.4.0
[0.3.0]: https://github.com/passionworkeer/latex-resume-skill/releases/tag/v0.3.0
[0.2.0]: https://github.com/passionworkeer/latex-resume-skill/releases/tag/v0.2.0
[0.1.0]: https://github.com/passionworkeer/latex-resume-skill/releases/tag/v0.1.0
