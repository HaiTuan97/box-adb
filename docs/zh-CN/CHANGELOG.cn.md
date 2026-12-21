# 更新日志（Changelog）

[English](../CHANGELOG.md) · [Tiếng Việt](../vi/CHANGELOG.vi.md) · [简体中文](CHANGELOG.cn.md) · [繁體中文](../zh-HK/CHANGELOG.hk.md) · [日本語](../ja/CHANGELOG.jp.md) · [Русский](../ru/CHANGELOG.ru.md)

---

## 未发布

### 新功能
- **设备端实时 UI 搜索：** `box-adb device find-text <query>` 现在通过 `findUiNodeJson` 读取当前无障碍树，而不再使用缓存快照；`tap-text <query>` 在一次 agent 连接中完成查找并点击节点中心。
- **带保护的 replay：** 录制的步骤可以携带 `wait` / `expect` 条件（含超时与轮询间隔）。`wait` 超时会跳过该操作；`expect` 失败只报告，不会重试操作。
- **Replay 指标：** replay 摘要现在报告轮询次数、等待时间以及 wait/expect 结果，支持文本和 `--json`。
- **全新的 UI dump：** `box-adb device dump-ui --refresh` 强制重新读取无障碍树。

### 改进
- 语义 replay 优先使用组合标识（id + 文本/描述），而不是 `android:id/title` 这类共享容器 id；仅当元素消失时才回退到坐标。
- `box-adb record show` 会打印每个步骤附带的 `wait` / `expect` guard。

---

## v0.2.0 — 2026-12-21

### 新功能
- **更轻量的统一工具集：** CLI 体积减少 40%（`2.7 MB`），安装更快、开箱即用。
- **可直接替换 `adb` 和 `scrcpy`：** 保留现有命令与工作流，并自动支持友好的设备别名，无需再记长 serial。
- **跨平台投屏：** 在 **macOS、Windows 和 Linux** 上完整投屏并支持音频——无需另装 FFmpeg。
- **单机与多机控制更快：** 日常操作和多台手机并行运行都有显著提升。
- **扩展 AI Agent 工具集：** MCP 工具从 25 个增至 **30 个**，新增无线配对、剪贴板和设备日志。
- **新文档与迁移指南：** 新增 `adb` / `scrcpy` / `box-adb` 命令对照表（[`CLI_MATRIX.md`](../CLI_MATRIX.md)）和双语 benchmark 表（[`BENCHMARK.md`](../BENCHMARK.md)）。

### 改进
- 截图、UI 树读取、触摸/按键输入和会话重连都有显著提速（见 [`BENCHMARK.md`](../BENCHMARK.md)）。
- 提升稳定性与安全性，并让旧版本设备升级更顺畅。
- 更新 `v0.2.0` 视觉素材以及 macOS、Linux、Windows 发布包。

---

## v0.1.0 — 2026-12-20

### 新功能
- **`box-adb` 首个预览版：** 在 CLI、AI Agent（MCP）和投屏中快速控制 Android。
- **智能 UI 控制与直接文本输入：** 结构化 UI 树、按节点 tap/swipe、原生 UTF-8 与越南语输入（无 IME 问题）以及快速截图。
- **设备、应用和文件管理：** 设备别名、实时插拔检测、双向文件传输、应用安装/启动/停止以及端口自动清理。
- **为 AI Agent 准备：** 初始 **25 个 MCP 工具**。
- **首批 macOS、Linux、Windows 构建与双语文档。**
