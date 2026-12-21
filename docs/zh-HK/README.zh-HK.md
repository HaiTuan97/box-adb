# box-adb

**用 Rust 重寫的 ADB，最高提速 823×。**

> 沒錯，這基準測試「不公平」。就像每次匯出 UI 樹都要等 2.4 秒一樣不公平。

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× 最佳提速`

[English](../../README.md) · [Tiếng Việt](../vi/README.vi.md) · [简体中文](../zh-CN/README.zh-CN.md) · **繁體中文 (香港)** · [日本語](../ja/README.ja.md) · [한국어](../ko/README.ko.md) · [Русский](../ru/README.ru.md) · [Español](../es/README.es.md) · [Português](../pt-BR/README.pt-BR.md) · [Bahasa Indonesia](../id/README.id.md) · [Français](../fr/README.fr.md) · [Deutsch](../de/README.de.md) · [हिन्दी](../hi/README.hi.md) · [العربية](../ar/README.ar.md) · [ไทย](../th/README.th.md) · [Changelog](../CHANGELOG.md)

![box-adb — 我們用 Rust 重寫了 ADB。最高提速 823×。](../../pr-images/box-adb-pr-1-benchmark_hk.png)

## 什麼是 box-adb？

`box-adb` 是純 Rust 實作的 ADB 用戶端與裝置自動化工具包。它透過本機正在運行的 ADB 伺服器（`127.0.0.1:5037`）以標準 ADB 協定通訊——不會取代原有守護進程——並以四種形態提供：Rust 函式庫、主機 CLI、面向 AI Agent 的 MCP 伺服器，以及螢幕鏡像工具。

專為在 Mac 上驅動真實 Android 手機的團隊打造：Pixel 5（`redfin`，Android 14）與 Galaxy Z Fold 3（`q2q`，Android 15）。

## 核心亮點

- **一套核心，三種前端** — 函式庫、CLI 與 MCP 伺服器共用完全一致的行為，避免各自衍生出零散指令。
- **裝置別名** — 使用 `pixel5` / `zfold3` 取代冗長序號；多裝置場景下仍支援序號。
- **結構化 UI** — 快照 UI 樹、按節點搜尋，然後直接對該節點點擊 / 滑動 / 長按，無須猜測座標。
- **直接文字輸入** — 帶聲調的越南文、Emoji 及中英越混排皆以 UTF-8 直接注入，徹底免除輸入法亂碼。
- **極速截圖** — 720p 畫面快取僅 1.51 ms（即時擷取 14.97–67.78 ms）。
- **雙向檔案傳輸** — 推送、拉取及目錄瀏覽。
- **應用程式管理** — 安裝、解除安裝、啟動與強制停止。
- **整潔的 ADB 工作階段** — 工作階段結束時自動清理 `forward` 與 `reverse` 埠轉發。
- **Logcat 與 Wi-Fi 配對** — 直接內建於 CLI 與 MCP 伺服器。
- **螢幕鏡像** — 透過 `box-mirror` 支援含輸入控制的投屏。
- **裝置監聽器** — 插拔手機時自動更新裝置清單。

## 基準測試

2026-12-21 於 **Galaxy Z Fold 3 (Android 15)** 與 **Pixel 5 (Android 14)** 透過 USB 即時實測。數值越低越好。完整單機與雙機數據表請參閱：[`BENCHMARK.md`](../BENCHMARK.md) · [`BENCHMARK.vi.md`](../vi/BENCHMARK.vi.md)。

| 任務 | adb / scrcpy 5.1 | box-adb v0.2.0 | 加速比 |
| :--- | ---: | ---: | ---: |
| 720p 螢幕截圖 (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| UI 樹快照 (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| 工作階段重連 (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| 點擊與按鍵輸入 (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 雙機並行：截圖 | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 雙機並行：完整 10 步工作流 | 4,179.16 ms | **44.48 ms** | **94.0×** |

單一裝置操作**最高提速 823×**，雙機並行控制**提速 94×**（`4.18 s → 44.5 ms`）。

補充說明：`adb` 每條指令都須冷啟動進程，而 `box-adb` 維持長連線熱工作階段。這就是「不公平」的地方——亦是用家最直接感受到的流暢度差距。

![爭議與細節 — 但用家只在意流不流暢。](../../pr-images/box-adb-pr-2-controversy_hk.png)

## 功能對比

![功能對比 — adb vs scrcpy vs box-adb](../../pr-images/box-adb-pr-3-comparison_hk.png)

| 功能 | adb | scrcpy | box-adb |
| :--- | :---: | :---: | :---: |
| 螢幕鏡像 + 鍵鼠控制 | 不支援 | 支援 | 支援 (`box-mirror`) |
| 結構化 UI 樹 | 有限 (原始 XML) | 不支援 | 支援 |
| 按 UI 節點搜尋並點擊 | 不支援 | 不支援 | 支援 |
| 按鍵事件 | 支援 | 支援 | 支援 |
| 滑動 / 長按 | 支援 | 支援 | 支援 |
| Unicode 與多語言文字輸入 | 有限 | 支援 (剪貼簿) | 支援 |
| 螢幕截圖 | 支援 | 不支援 | 支援 |
| 應用程式管理 (安裝 / 解除安裝 / 啟動 / 停止) | 支援 | 有限 (APK 安裝) | 支援 |
| 雙向檔案傳輸 | 支援 | 有限 (拖放 APK) | 支援 |
| 埠轉發 / 反向代理 | 支援 | 透過 adb | 支援 |
| Logcat | 支援 | 不支援 | 支援 |
| Wi-Fi 配對 | 支援 | 透過 adb | 支援 |
| 裝置別名 | 不支援 | 不支援 | 支援 |
| 多裝置控制 | 支援 (序號) | 支援 (序號) | 支援 (別名或序號) |
| Agent API (MCP) | 不支援 | 不支援 | 支援 |

## 專案結構

| Crate | 職責 |
| :--- | :--- |
| `box-adb` | 基於 ADB 伺服器的用戶端：Shell、檔案同步、埠轉發/反向代理、Logcat、無線配對、應用安裝、裝置監聽、別名管理 |
| `box-device-proto` | 主機端與裝置端代理共用的控制協定 |
| `box-device-client` | 裝置端代理的主機用戶端 |
| `box-ui-tree` | UI 層級模型、選擇器及 ADB UI 匯出解析 |
| `box-device-agent` | Android 裝置端代理 (JNI, cdylib) |
| `box-device-cli` | 主機 CLI：裝置、應用、檔案、文字輸入與 UI 檢查 |
| `box-mirror` | 支援輸入、音訊與 macOS VideoToolbox 硬體解碼的螢幕鏡像 |
| `box-device-mcp` | 向 AI Agent 暴露 30 個工具的 MCP 伺服器 |

## 快速開始

### 一行指令安裝 (macOS、Linux 與 Windows)

自動下載最新版本、驗證 SHA-256、安裝 `box-adb` + `box-mirror`、設定 Shell（`PATH`、守護進程加速、`adb`/`scrcpy` 別名）並啟動守護進程：

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

<details>
<summary>安裝選項（鎖定版本、保留原 adb/scrcpy 別名、離線安裝包、解除安裝）</summary>

```sh
# 指定版本或跳過加入 adb/scrcpy 別名
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --version v0.2.0 --no-aliases

# 從已下載的發佈封存檔離線安裝
sh install.sh --from-file ./box-adb-0.2.0-macos-universal.tar.gz

# 徹底解除安裝
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --uninstall
```

</details>

### 或讓你的 AI Agent 自動安裝

將以下提示詞複製貼上到 Claude Code、OpenCode、Cursor、Codex 或 Antigravity 中：

```text
Install box-adb on my machine and wire up its MCP server:
1. Check my OS and run the official installer:
   - macOS / Linux: curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
   - Windows (PowerShell): irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
2. Verify installation with `box-adb --box-version` and list connected Android devices (`box-adb devices -l`).
3. Register `box-adb mcp` (stdio) in my active AI agent / MCP config if not already configured, and test it with `echo '{"jsonrpc":"2.0","id":1,"method":"initialize"}' | box-adb mcp`.
4. Report the installed version, connected devices (or remind me to enable USB Debugging if none are attached), and confirm MCP is ready.
```

### 日常指令

安裝完成後（確保 Android 手機已開啟 USB 偵錯）：

```sh
# 裝置與別名
box-adb device devices
box-adb device alias set pixel5 08101FDD4000BP
box-adb device status pixel5

# 應用與輸入
box-adb device apps
box-adb device launch com.instagram.barcelona pixel5
box-adb device type "Xin chào 👋" pixel5

# 檔案與 UI
box-adb device ls /sdcard/Download
box-adb device pull /sdcard/Download/photo.jpg
box-adb device install app.apk
box-adb device dump-ui pixel5
box-adb device find-text "Threads" pixel5
```

### 從發佈封存檔手動安裝

從 [GitHub Releases](https://github.com/bizbox-asia/box-adb/releases) 下載對應作業系統的封存檔。每個封存檔均內嵌 Android ARM64 代理並包含 `box-adb`（Windows 為 `box-adb.exe`，macOS 另含 `box-mirror`）。解壓縮時請保留其授權檔案。ADB 伺服器由 Platform Tools 提供。

```sh
./box-adb devices -l
./box-adb --box-version
./box-adb device status pixel5
./box-adb mcp
./box-adb mirror --serial pixel5
```

Windows 請使用 `box-adb.exe`。螢幕鏡像支援 macOS (VideoToolbox)、Windows 與 Linux (靜態 OpenH264)。ADB 指令保留 Platform Tools 的語法、輸出與結束狀態，且 `-s <alias>` / `ANDROID_SERIAL=<alias>` 會自動解析已儲存的裝置別名。如需無縫遷移，可加入 `alias adb="box-adb"` 與 `alias scrcpy="box-adb mirror"`（或將 `adb`/`scrcpy` 符號連結至 `box-adb`）。若官方 `adb` 不在 `PATH` 中，可設定 `BOX_ADB_ADB_PATH`。現有別名儲存在 `~/.config/box-adb/devices.conf`。

升級運行舊版 Box 代理的裝置時，請先關閉舊版鏡像視窗並執行 `box-adb device upgrade-agent SERIAL_OR_ALIAS`，以在所選裝置上平滑交接 Android UI 自動化工作階段。

## MCP 伺服器

MCP 伺服器提供 **30 個工具**：

- **裝置** (5): `box_device_list`, `box_device_status`, `box_device_pair`, `box_device_connect`, `box_device_disconnect`
- **UI** (7): `box_ui_snapshot`, `box_ui_find`, `box_ui_tap`, `box_key`, `box_text`, `box_swipe`, `box_long_press`
- **螢幕** (2): `box_screenshot`, `box_screen`
- **應用** (5): `box_device_apps`, `box_device_launch`, `box_device_force_stop`, `box_app_install`, `box_app_uninstall`
- **檔案** (3): `box_fs_list`, `box_fs_pull`, `box_fs_push`
- **Shell 與系統** (5): `box_shell`, `box_shell_ro`, `box_intent`, `box_clipboard`, `box_logcat`
- **連接埠** (3): `box_reverse_list`, `box_reverse_add`, `box_reverse_remove`

```sh
# 透過 stdio 啟動 MCP 伺服器
box-adb mcp
```

## 配合 a2a 使用

[a2a](https://a2a.bizbox.asia) 將運行你所有 Agent 的機器連接成一個網格。將手機插在運行 `box-device-mcp` 的 Mac 上並加入網格，其他任意節點上的 Agent 即可透過 `box_*` 工具遠端操控裝置。

```sh
curl -fsSL https://a2a.bizbox.asia/install.sh | sh
a2a init --name pixel5-mac --mode opencode --workspace .
a2a setup-mcp --target opencode
a2a serve --name pixel5-mac
```

從另一部機器遠端調度：

```sh
a2a send pixel5-mac "snapshot the UI and tap the Like button"
```

文件：[a2a.bizbox.asia](https://a2a.bizbox.asia)

## 文件

- [`CHANGELOG.md`](../CHANGELOG.md) — 發佈歷史（[Tiếng Việt](../vi/CHANGELOG.vi.md)）
- [`CLI_MATRIX.md`](../CLI_MATRIX.md) — `adb` | `scrcpy` | `box-adb` CLI 對照表、系統支援與遷移指南（[Tiếng Việt](../vi/CLI_MATRIX.vi.md)）
- [`BENCHMARK.md`](../BENCHMARK.md) — 雙語基準測試數據（[Tiếng Việt](../vi/BENCHMARK.vi.md)）

## 授權條款

`box-adb` 版權歸 © Bizbox.asia 所有。

發行版使用主機安裝的 Android SDK Platform Tools。該獨立取得的發佈版適用 AOSP ADB 與 libusb 授權條款。元件歸屬聲明記錄於 [NOTICE](../../NOTICE)。
