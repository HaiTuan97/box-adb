# box-adb

**用 Rust 重写的 ADB，最高提速 823×。**

> 是的，这个基准测试“不公平”。就像每次导出 UI 树都要等 2.4 秒一样不公平。

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× 最佳提速`

[English](../../README.md) · [Tiếng Việt](../vi/README.vi.md) · **简体中文** · [繁體中文 (香港)](../zh-HK/README.zh-HK.md) · [日本語](../ja/README.ja.md) · [한국어](../ko/README.ko.md) · [Русский](../ru/README.ru.md) · [Español](../es/README.es.md) · [Português](../pt-BR/README.pt-BR.md) · [Bahasa Indonesia](../id/README.id.md) · [Français](../fr/README.fr.md) · [Deutsch](../de/README.de.md) · [हिन्दी](../hi/README.hi.md) · [العربية](../ar/README.ar.md) · [ไทย](../th/README.th.md) · [Changelog](../CHANGELOG.md)

![box-adb — 我们用 Rust 重写了 ADB。最高提速 823×。](../../pr-images/box-adb-pr-1-benchmark_cn.png)

## 什么是 box-adb？

`box-adb` 是一个纯 Rust 实现的 ADB 客户端与设备自动化工具包。它通过本机已在运行的 ADB 服务器（`127.0.0.1:5037`）使用标准 ADB 协议通信——不会替换原有守护进程——并以四种形态提供：Rust 库、主机 CLI、面向 AI Agent 的 MCP 服务器，以及屏幕镜像工具。

专为在 Mac 上驱动真实 Android 手机的团队打造：Pixel 5（`redfin`，Android 14）和 Galaxy Z Fold 3（`q2q`，Android 15）。

## 核心亮点

- **一套核心，三种前端** — 库、CLI 与 MCP 服务器共享完全一致的行为，避免各自演化出割裂的命令。
- **设备别名** — 使用 `pixel5` / `zfold3` 替代冗长的序列号；多设备场景下仍支持序列号。
- **结构化 UI** — 快照 UI 树、按节点查找，然后直接对该节点执行点击 / 滑动 / 长按，无需猜测坐标。
- **直接文本输入** — 带声调的越南语、Emoji 及中英越混排均以 UTF-8 直接注入，彻底告别输入法乱码。
- **极速截图** — 720p 画面缓存仅 1.51 ms（实时抓帧 14.97–67.78 ms）。
- **双向文件传输** — 推送、拉取及目录浏览。
- **应用管理** — 安装、卸载、启动与强制停止。
- **整洁的 ADB 会话** — 会话结束时自动清理 `forward` 与 `reverse` 端口映射。
- **Logcat 与 Wi-Fi 配对** — 直接集成在 CLI 与 MCP 服务器中。
- **屏幕镜像** — 通过 `box-mirror` 支持带输入控制的投屏。
- **设备监听器** — 插拔手机时自动更新设备列表。

## 基准测试

2026-12-21 在 **Galaxy Z Fold 3 (Android 15)** 与 **Pixel 5 (Android 14)** 上通过 USB 实时实测。数值越低越好。完整单机与双机数据表请见：[`BENCHMARK.md`](../BENCHMARK.md) · [`BENCHMARK.vi.md`](../vi/BENCHMARK.vi.md)。

| 任务 | adb / scrcpy 5.1 | box-adb v0.2.0 | 加速比 |
| :--- | ---: | ---: | ---: |
| 720p 屏幕截图 (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| UI 树快照 (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| 会话重连 (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| 点击与按键输入 (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 双机并行：截图 | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 双机并行：完整 10 步工作流 | 4,179.16 ms | **44.48 ms** | **94.0×** |

单设备操作**最高提速 823×**，双机并行控制**提速 94×**（`4.18 s → 44.5 ms`）。

补充说明：`adb` 每条命令都需要冷启动进程，而 `box-adb` 维持长连接热会话。这就是“不公平”的地方——也是用户最直观感受到的流畅度差异。

![争议与细节 — 但用户只关心卡不卡。](../../pr-images/box-adb-pr-2-controversy_cn.png)

## 功能对比

![功能对比 — adb vs scrcpy vs box-adb](../../pr-images/box-adb-pr-3-comparison_cn.png)

| 功能 | adb | scrcpy | box-adb |
| :--- | :---: | :---: | :---: |
| 屏幕镜像 + 键鼠控制 | 不支持 | 支持 | 支持 (`box-mirror`) |
| 结构化 UI 树 | 有限 (原始 XML) | 不支持 | 支持 |
| 按 UI 节点查找并点击 | 不支持 | 不支持 | 支持 |
| 按键事件 | 支持 | 支持 | 支持 |
| 滑动 / 长按 | 支持 | 支持 | 支持 |
| Unicode 与多语言文本输入 | 有限 | 支持 (剪贴板) | 支持 |
| 屏幕截图 | 支持 | 不支持 | 支持 |
| 应用管理 (安装 / 卸载 / 启动 / 停止) | 支持 | 有限 (APK 安装) | 支持 |
| 双向文件传输 | 支持 | 有限 (拖放 APK) | 支持 |
| 端口转发 / 反向代理 | 支持 | 通过 adb | 支持 |
| Logcat | 支持 | 不支持 | 支持 |
| Wi-Fi 配对 | 支持 | 通过 adb | 支持 |
| 设备别名 | 不支持 | 不支持 | 支持 |
| 多设备控制 | 支持 (序列号) | 支持 (序列号) | 支持 (别名或序列号) |
| Agent API (MCP) | 不支持 | 不支持 | 支持 |

## 项目结构

| Crate | 职责 |
| :--- | :--- |
| `box-adb` | 基于 ADB 服务器的客户端：Shell、文件同步、端口转发/反向代理、Logcat、无线配对、应用安装、设备监听、别名管理 |
| `box-device-proto` | 主机端与设备端代理共享的控制协议 |
| `box-device-client` | 设备端代理的主机客户端 |
| `box-ui-tree` | UI 层级模型、选择器及 ADB UI 导出解析 |
| `box-device-agent` | Android 设备端代理 (JNI, cdylib) |
| `box-device-cli` | 主机 CLI：设备、应用、文件、文本输入与 UI 检查 |
| `box-mirror` | 支持输入、音频与 macOS VideoToolbox 硬件解码的屏幕镜像 |
| `box-device-mcp` | 向 AI Agent 暴露 30 个工具的 MCP 服务器 |

## 快速开始

### 一行命令安装 (macOS、Linux 与 Windows)

自动下载最新版本、校验 SHA-256、安装 `box-adb` + `box-mirror`、配置 Shell（`PATH`、守护进程加速、`adb`/`scrcpy` 别名）并启动守护进程：

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

<details>
<summary>安装选项（锁定版本、保留原 adb/scrcpy 别名、离线安装包、卸载）</summary>

```sh
# 指定版本或跳过添加 adb/scrcpy 别名
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --version v0.2.0 --no-aliases

# 从已下载的发布归档离线安装
sh install.sh --from-file ./box-adb-0.2.0-macos-universal.tar.gz

# 彻底卸载
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --uninstall
```

</details>

### 或让你的 AI Agent 自动安装

将以下提示词复制粘贴到 Claude Code、OpenCode、Cursor、Codex 或 Antigravity 中：

```text
Install box-adb on my machine and wire up its MCP server:
1. Check my OS and run the official installer:
   - macOS / Linux: curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
   - Windows (PowerShell): irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
2. Verify installation with `box-adb --box-version` and list connected Android devices (`box-adb devices -l`).
3. Register `box-adb mcp` (stdio) in my active AI agent / MCP config if not already configured, and test it with `echo '{"jsonrpc":"2.0","id":1,"method":"initialize"}' | box-adb mcp`.
4. Report the installed version, connected devices (or remind me to enable USB Debugging if none are attached), and confirm MCP is ready.
```

### 日常命令

安装完成后（确保 Android 手机已开启 USB 调试）：

```sh
# 设备与别名
box-adb device devices
box-adb device alias set pixel5 08101FDD4000BP
box-adb device status pixel5

# 应用与输入
box-adb device apps
box-adb device launch com.instagram.barcelona pixel5
box-adb device type "Xin chào 👋" pixel5

# 文件与 UI
box-adb device ls /sdcard/Download
box-adb device pull /sdcard/Download/photo.jpg
box-adb device install app.apk
box-adb device dump-ui pixel5
box-adb device find-text "Threads" pixel5
```

### 从发布归档手动安装

从 [GitHub Releases](https://github.com/bizbox-asia/box-adb/releases) 下载对应操作系统的归档包。每个归档包均内嵌 Android ARM64 代理并包含 `box-adb`（Windows 为 `box-adb.exe`，macOS 另含 `box-mirror`）。解压时请保留其许可文件。ADB 服务器由 Platform Tools 提供。

```sh
./box-adb devices -l
./box-adb --box-version
./box-adb device status pixel5
./box-adb mcp
./box-adb mirror --serial pixel5
```

Windows 下请使用 `box-adb.exe`。屏幕镜像支持 macOS (VideoToolbox)、Windows 与 Linux (静态 OpenH264)。ADB 命令保留 Platform Tools 的语法、输出与退出码，且 `-s <alias>` / `ANDROID_SERIAL=<alias>` 会自动解析已保存的设备别名。如需无缝迁移，可添加 `alias adb="box-adb"` 与 `alias scrcpy="box-adb mirror"`（或将 `adb`/`scrcpy` 软链至 `box-adb`）。若官方 `adb` 不在 `PATH` 中，可设置 `BOX_ADB_ADB_PATH`。现有别名保存在 `~/.config/box-adb/devices.conf`。

升级运行旧版 Box 代理的设备时，请先关闭旧版镜像窗口并运行 `box-adb device upgrade-agent SERIAL_OR_ALIAS`，以在所选设备上平滑交接 Android UI 自动化会话。

## MCP 服务器

MCP 服务器提供 **30 个工具**：

- **设备** (5): `box_device_list`, `box_device_status`, `box_device_pair`, `box_device_connect`, `box_device_disconnect`
- **UI** (7): `box_ui_snapshot`, `box_ui_find`, `box_ui_tap`, `box_key`, `box_text`, `box_swipe`, `box_long_press`
- **屏幕** (2): `box_screenshot`, `box_screen`
- **应用** (5): `box_device_apps`, `box_device_launch`, `box_device_force_stop`, `box_app_install`, `box_app_uninstall`
- **文件** (3): `box_fs_list`, `box_fs_pull`, `box_fs_push`
- **Shell 与系统** (5): `box_shell`, `box_shell_ro`, `box_intent`, `box_clipboard`, `box_logcat`
- **端口** (3): `box_reverse_list`, `box_reverse_add`, `box_reverse_remove`

```sh
# 通过 stdio 启动 MCP 服务器
box-adb mcp
```

## 配合 a2a 使用

[a2a](https://a2a.bizbox.asia) 将运行你所有 Agent 的机器连接成一个网格。将手机插在运行 `box-device-mcp` 的 Mac 上并加入网格，其他任意节点上的 Agent 即可通过 `box_*` 工具远程操控设备。

```sh
curl -fsSL https://a2a.bizbox.asia/install.sh | sh
a2a init --name pixel5-mac --mode opencode --workspace .
a2a setup-mcp --target opencode
a2a serve --name pixel5-mac
```

从另一台机器远程调度：

```sh
a2a send pixel5-mac "snapshot the UI and tap the Like button"
```

文档：[a2a.bizbox.asia](https://a2a.bizbox.asia)

## 文档

- [`CHANGELOG.md`](../CHANGELOG.md) — 发布历史（[Tiếng Việt](../vi/CHANGELOG.vi.md)）
- [`CLI_MATRIX.md`](../CLI_MATRIX.md) — `adb` | `scrcpy` | `box-adb` CLI 对照表、系统支持与迁移指南（[Tiếng Việt](../vi/CLI_MATRIX.vi.md)）
- [`BENCHMARK.md`](../BENCHMARK.md) — 双语基准测试数据（[Tiếng Việt](../vi/BENCHMARK.vi.md)）

## 许可证

`box-adb` 版权归 © Bizbox.asia 所有。

发行版使用主机安装的 Android SDK Platform Tools。该独立获取的分发版适用 AOSP ADB 与 libusb 许可条款。组件归属声明记录在 [NOTICE](../../NOTICE) 中。
