# 编辑器界面与组件复用

界面参考 [Tea Button](https://tea-design.github.io/component/button)、[Tea Select](https://tea-design.github.io/component/select)、[Tea Modal](https://tea-design.github.io/component/modal) 的主次操作、紧凑控件与浮层交互：一个蓝色主操作、白底灰边次操作、图标操作、30px 控件和 8px 间距节奏。文档纸张与界面样式分离。

公开 npm 的 `tea-component@2.8.0` 标注 `UNLICENSED`（2026-10-25 核对），因此本项目没有将该包或其 CSS/SVG 复制、打包或重新发布。这里是依据交互规范独立实现的 MIT 组件，不宣称使用官方 Tea React 包或获得官方认证。

- `frontend/ui/components.js`：SVG Icon、Button、Select、Field、Group、Panel、Popup、Dialog、TemplateCard。按钮统一 type、禁用、焦点和可访问名称；popup 支持 Escape、外部点击和单浮层；dialog 复用原生焦点约束与返回焦点。
- `frontend/ui/shell.js`：组合页面布局、工具栏、表单和弹层；字号选项统一生成。
- `frontend/ui/paper.css`：只处理可编辑 A4 的模板排版，不让应用控件样式影响简历正文。
- `skills/latex-resume/assets/editor/styles.css`：应用设计变量、组件状态与响应式布局。
- `frontend/editor.js`：保留保存、编译、模板设置与 Tiptap 命令逻辑。界面组件不持有简历内容，不修改验证或导出门槛。

模板卡片与图标卡片复用按钮基础组件，动态内容通过 DOM text/node 插入，不使用字符串拼接 HTML。所有界面图标为本项目手绘 SVG path，不使用 emoji。金融缩略图从同一虚构量化示例的真实 PDF 渲染。

## 本轮本地验证

- 生产 bundle 构建通过，21 项前端测试、31 项编辑服务测试通过。
- 外部 Chrome：金融分类展示 8 套真实缩略图；量化研究 / 投行经典切换后内容保留并生成单页预览。
- 链接使用统一表单弹窗；无效 URL 留在弹窗并提示，合法 URL 插入成功，可撤销恢复原文。
- 全文字号通过排版设置更新；Escape 关闭浮层；新预览完成前 PDF 导出保持禁用。
- 此文档记录本地改版验收，不代表 v0.6.0 已发布文件发生变化。
- 量化开发与交易策略均完成单页 PDF 同步；切回量化研究作为交付页面。编辑器链累计实际编译报告均通过，模板切换及链接撤销后正文与原始量化示例一致。
