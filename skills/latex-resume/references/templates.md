# 可切换 LaTeX 模板

20 套模板接收同一个受限 Markdown 格式。切换不会重写经历、移动文字或推断内容类型；标题、边距、栏目布局等由模板定义，文字大小和粗体仍由用户控制。

| ID | 名称 | 布局与来源 |
| --- | --- | --- |
| classic | 经典单栏 | 原有紧凑单栏，保留 resume-chinese 的 MIT 署名 |
| minimal | 简洁单栏 | 适配 sb2nov/resume 的 MIT 单栏设计，保留标题横线与留白 |
| two-column | 彩色双栏 | 适配 jankapunkt/latexcv 的 MIT 双栏设计，正文按源顺序流入左右栏 |
| compact | 紧凑单栏 | 本项目实现，黑白无横线、紧凑行距；适合较长工程履历 |
| modern | 现代左对齐 | 本项目实现，左对齐头部、青绿色层级与浅底栏目标题 |

| investment-banking | 投行经典 | 金融 / 量化；衬线英文 / 中文黑体 · 居中页眉 · 细线栏目 |
| quant-research | 量化研究 | 金融 / 量化；衬线英文 / 中文黑体 · 左对齐页眉 · 双线栏目 |
| quant-developer | 量化开发 | 金融 / 量化；中英文无衬线 · 左对齐页眉 · 竖线栏目 |
| asset-management | 资产管理 | 金融 / 量化；衬线英文 / 中文黑体 · 居中页眉 · 纯文字栏目 |
| risk-analytics | 风险分析 | 金融 / 量化；中英文无衬线 · 左对齐页眉 · 细线栏目 |
| trading | 交易策略 | 金融 / 量化；中英文无衬线 · 右对齐页眉 · 双线栏目 |
| equity-research | 证券研究 | 金融 / 量化；衬线英文 / 中文黑体 · 左对齐页眉 · 浅底栏目 |
| private-equity | 私募投资 | 金融 / 量化；衬线英文 / 中文黑体 · 居中页眉 · 双线栏目 |
| academic | 学术履历 | 学术 / 研究；衬线英文 / 中文黑体 · 左对齐页眉 · 纯文字栏目 |
| research-engineer | 研究工程 | 学术 / 研究；中英文无衬线 · 左对齐页眉 · 竖线栏目 |
| graduate | 应届毕业生 | 通用 / 工程；中英文无衬线 · 居中页眉 · 浅底栏目 |
| executive | 资深管理 | 通用 / 工程；衬线英文 / 中文黑体 · 左对齐页眉 · 细线栏目 |
| consulting | 咨询顾问 | 通用 / 工程；中英文无衬线 · 居中页眉 · 双线栏目 |
| engineering | 工程技术 | 通用 / 工程；中英文无衬线 · 左对齐页眉 · 纯文字栏目 |
| editorial | 编辑出版 | 通用 / 工程；衬线英文 / 中文黑体 · 右对齐页眉 · 竖线栏目 |

具体固定提交、改动和完整许可证随 `assets/templates/` 分发。新增模板共用现有图标/字号宏；英文可用随包分发的 TeX Gyre Termes 衬线字体，中文保持 Noto Sans SC，未引入上游示例人物资料、照片或商业字体。它们是兼容当前内容格式的适配版，不声称逐像素复刻原项目。

## 使用

编辑器点击「选择模板」，查看真实 LaTeX 缩略图后选择；等待新预览完成，再导出 PDF 或 PNG。命令行从项目根目录运行：

```sh
.venv/bin/python skills/latex-resume/scripts/build.py \
  --source private/resume.md --output output/resume-minimal \
  --template minimal --font-size 10.5 --pages 1
```

不同排版会改变换行和页数。内容过长时，调整内容或预期页数，不要把失败或旧模板的输出作为新版交付。双栏不等于所有招聘系统都能正确读取；需要兼容特定系统时，先使用单栏并检查文本提取。

## 添加模板

先核对源码和资产许可，再提供相同的 LaTeX 宏接口并注册到 `scripts/templates.py`。生成器只接受注册 ID，不接收外部路径。对同一中英文内容实际编译，保留正文比对、日志和逐页视觉检查。缩略图放 `assets/templates/thumbnails/<id>.png`，仅使用公开虚构内容。新模板需要在 CI 中加入构建覆盖。

新增 compact/modern 的研究与许可边界见仓库 `docs/TEMPLATE-RESEARCH-20261025.md`。compact 的单栏顺序已通过文本提取检查，但没有承诺任何招聘系统的 ATS 解析结果。

新增15套为本项目基于已有MIT宏实现的主题，不是上游模板的逐像素移植。布局定义在 `assets/templates/collection.json`，源码生成器在仓库 `scripts/create-template-collection.py`。TeX与浏览器共用衬线字体文件；来源、哈希、GUST字体许可位于 `assets/serif-fonts/`。

## 中英文示例

所有 20 套排版均支持中文和英文。编辑器模板选择器默认使用中文缩略图，可切换为 English；这仅改变示例图片，不修改当前简历。切换排版始终保留正文语言与内容。中文量化虚构示例位于 `assets/templates/example-quant-zh.md`，英文示例为 `example-quant.md`。若工作区正文原本为英文，切换排版后仍为英文；请导入自己的中文 Markdown，或使用中文示例新建独立工作区。
