# 模板研究与本次取舍（2026-10-25）

本次只完善可切换简历模板，延续 Markdown → 同一宏接口 → Tectonic → 真实 PDF 的路径。公开例子全部使用项目自带虚构中英文人物，没有采用上游简历项目的人物内容、照片、PDF 或字体。研究页面为当日只读查看，未拉取或执行上游程序。

| 项目与一手资料 | 已核对许可 | 可借鉴的排版与本项目取舍 |
| --- | --- | --- |
| [Awesome-CV](https://github.com/posquit0/Awesome-CV)、[README](https://github.com/posquit0/Awesome-CV/blob/master/README.md) | LPPL-1.3c（仓库标识） | 姓名与正文形成鲜明层级、少量强调色；本次采用独立写出的青绿色层级，不引入其 class、LuaLaTeX/HarfBuzz、Roboto 或 Font Awesome 依赖。 |
| [AltaCV](https://github.com/liantze/AltaCV)、[LICENSE.md](https://github.com/liantze/AltaCV/blob/main/LICENSE.md) | LPPL 1.3 或更高；维护者 LianTze Lim | 以颜色和栏目分组帮助扫读。保留单栏顺序，避免为布局引入侧栏、照片或图形化技能评分。 |
| [RenderCV](https://github.com/rendercv/rendercv)、[README](https://github.com/rendercv/rendercv/blob/main/README.md) | MIT（仓库标识） | 内容与主题分离、统一日期与层级、主题应有实质差异；延续现有受限 Markdown，不新增 YAML/Typst 迁移或第二渲染器。 |
| [Jake's Resume](https://github.com/jakegut/resume)、[README](https://github.com/jakegut/resume/blob/master/README.md) | MIT（仓库标识）；仓库已归档 | 工程师单栏、简洁头部、紧凑经历条目；compact 采用黑白无栏线结构与更紧凑垂直节奏，但不复制其源码或真实履历。Jake 项目明确基于 sb2nov/resume，不能把二者当作完全独立来源。 |

## 实现

- `compact`：12 mm 左右边距、11 mm 上下边距，20 pt 居中姓名；11 pt 无横线栏目标题，7/3 pt 栏目前后距，3 pt 经历间距。目标是较长工程履历的清晰单栏文本，而非承诺某个 ATS 的评分。
- `modern`：16 mm 左右边距、15 mm 上下边距，26 pt 左对齐姓名和联系方式；青绿色姓名/强调、低饱和浅底栏目标题，11/6 pt 栏目前后距。用留白、标题块和对齐产生区别，正文仍按源顺序流动。
- 两套布局在本项目既有宏上实现，不直接移植上述项目 class/source。实现以本项目 minimal.tex 为起点，因此继续携带 sb2nov/resume 的 MIT notice；共同宏与字体加载继续保留 zheyuye/resume-chinese 的 MIT notice。没有引入其他项目源码资产，不暗示上游认可。
- 所有模板 ID 仍为固定白名单。许可证文件由模板登记提供，避免新模板构建时碰到旧的三 ID 硬编码。编辑器通过元数据识别 `header_align` 与 `section_style`。

## 验证范围

对 `example-zh.md` 与 `example-en.md` 分别构建 compact/modern，要求一页、正文提取一致、编译日志无 overfull/缺字，并打开实际 PNG 检查。缩略图从这些真实 PDF 渲染，不能用 HTML 或绘图假造。实际结果见本任务验证记录与 `output/templates-20261025/<template>-<language>/verification.json`（本地忽略目录）。

未知边界：未对商业招聘 ATS 服务进行上传测试；单栏和文本顺序检查不能保证所有 ATS 正确识别语义。长姓名、长链接、用户自选字号和长内容仍可能改变页数；构建页数/溢出检查继续生效。

最终本地结果：四次构建均为 1 页，正文精确一致（中文 743 字符，英文 789 字符），无字体/溢出警告、无页外字符。已逐张打开四个最终 `preview-1.png` 检查姓名、联系方式、日期、栏目、项目符号和页边界：无遮挡或裁切，中文 modern 内容下缘留有余量；英文示例较短，保留自然留白，没有填充虚构经历。两张 320 px 宽缩略图由中文最终 PDF 渲染。

## v0.6.0 扩展至20套：金融、量化与研究

补充核对 [jgacton/LaTeX-CV-Template](https://github.com/jgacton/LaTeX-CV-Template)：README明确面向英国金融前台求职，MIT许可；其类文件分离头部、机构、职位及日期，对紧凑的金融履历有参考价值。本项目没有复制其类文件、示例人物或PDF。另核对 [moderncv/moderncv](https://github.com/moderncv/moderncv)（LPPL-1.3c），仅参考简明层级，未移植其类。RenderCV的主题集合用于比较不同对齐和内容/设计分离，而非导入另一套渲染引擎。

新增15套是本项目既有MIT宏的设计扩展，8套面向金融量化、2套研究、5套通用；加上原5套合计20套。金融岗位标签是选型提示，不会自动改写经历或承诺ATS/录用效果。区分维度包括：英文衬线/无衬线、左/中/右对齐页眉、无横线/细线/双线/浅底/竖线栏目、同排/两行/分隔线经历、纸张边距和垂直间距。完整设计表见 `skills/latex-resume/assets/templates/collection.json`。

英文衬线使用 [CTAN TeX Gyre](https://ctan.org/pkg/tex-gyre) 的 Termes regular/bold OTF原文件。来自官方CTAN镜像包，随包保留GUST字体许可、上游README与manifest，以及逐文件SHA-256；未改字形、文件名或字体名，中文继续使用Noto。两文件合计约280 KB，用户无需另装系统字体。没有下载商业金融模板或复制受限素材。

用于检验的 `example-quant.md` 只含虚构研究与工程经历，明确区分回测和实盘，避免借模板给用户添加收益数字。
