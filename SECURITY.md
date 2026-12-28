# 安全策略 / Security Policy

## 支持的版本 / Supported Versions

当前仅对最新发布的次版本与 `main` 分支提供安全修复：

| 版本 | 是否支持 |
| --- | --- |
| `main` / 最新稳定版（`1.0.x`） | ✅ 支持 |
| `0.8.x` – `0.9.x` | ⚠️ 建议升级至 `1.0.0` |
| `< 0.8.0` | ❌ 不再维护，请升级至最新版本 |

## 报告安全漏洞 / Reporting a Vulnerability

**请勿通过公开 GitHub Issue 提交未修复的安全漏洞。**

如发现安全问题，请通过以下方式私密报告：

1. **首选**：在仓库页面使用 **GitHub Private Vulnerability Reporting（Security → Advisories → Report a vulnerability）**。
2. 如暂无法使用上述入口，请在提交最小复现说明前联系维护者 `@passionworkeer`，不要在公开评论中贴出可用 Exploit 或真实个人隐私文件。

报告建议包含：
- 受影响组件（Markdown 解析、TeX 编译、SVG 处理、字体/下载校验、本地预览 HTTP 服务或前端编辑器）与版本号；
- 最小可复现输入（仅使用虚构文本，切勿附带真实简历或隐私信息）；
- 潜在影响评估及（如有）修复建议。

我们会在确认后尽快评估并在发布修复补丁后公开致谢（如报告者同意）。

## 项目安全边界说明 / Security Boundaries

本工具链在处理不可信简历文本、SVG 图标与本地预览请求时遵循以下纵深防御原则：

- **禁止 TeX Shell Escape**：Tectonic 强制 `--untrusted`，XeLaTeX 强制 `-no-shell-escape`，且编译任务带超时与进程组清理。
- **严格文本与路径校验**：所有 Markdown 文本与 URL 经转义后写入 TeX；头像、图标、工作区与输出目录均校验符号链接与路径穿越，不覆盖源文件。
- **SVG 安全白名单与哈希校验**：仅允许安全的矢量绘制元素与属性，拒绝 `<script>`、事件处理器、外部引用与非法 URI；内置资源与工具下载均强制 SHA-256 校验。
- **HTML 导出与隐私脱敏边界**：`latex-resume export --format html` 对全部文本执行严格 HTML 转义并仅放行 `http/https/mailto` 链接；`latex-resume redact` 离线执行确定性 PII 脱敏且不在 JSON 报告中回显原文；桌面端环境诊断报告复制前自动将本机路径用户名脱敏为 `<user>`。
- **整库备份与桌面端沙箱**：全库 ZIP 备份/恢复严格校验 `manifest.json` 逐文件 SHA-256、拒绝未登记文件与 Zip-Slip 路径穿越；Tauri v2 桌面端零本地 HTTP 端口、执行严格 WebView CSP、预览路径白名单沙箱与原子文件写入。
- **本地预览服务隔离**：浏览器模式预览服务仅监听 `127.0.0.1`，执行 `Host` / `Origin` 校验、常量时间 `X-Session-Token` 鉴权、严格 CSP 与 `Cache-Control: no-store`。
- **隐私隔离**：真实简历草稿、证据台账与产物默认保留在 `.gitignore` 覆盖的 `private/`、`output/` 中，从不上传至任何远程服务。
