# 更新日誌（Changelog）

[English](../CHANGELOG.md) · [Tiếng Việt](../vi/CHANGELOG.vi.md) · [简体中文](../zh-CN/CHANGELOG.cn.md) · [繁體中文](CHANGELOG.hk.md) · [日本語](../ja/CHANGELOG.jp.md) · [Русский](../ru/CHANGELOG.ru.md)

---

## 尚未發布

### 新功能
- **裝置端即時 UI 搜尋：** `box-adb device find-text <query>` 現在透過 `findUiNodeJson` 讀取目前的無障礙樹，而不再使用快取快照；`tap-text <query>` 在一次 agent 連線中完成尋找並點擊節點中心。
- **受保護的 replay：** 錄製的步驟可以帶 `wait` / `expect` 條件（含逾時與輪詢間隔）。`wait` 逾時會略過該操作；`expect` 失敗只會回報，不會重試操作。
- **Replay 指標：** replay 摘要現在回報輪詢次數、等待時間與 wait/expect 結果，支援文字與 `--json`。
- **全新的 UI dump：** `box-adb device dump-ui --refresh` 強制重新讀取無障礙樹。

### 改進
- 語意 replay 優先使用組合識別（id + 文字/描述），而不是 `android:id/title` 這類共用容器 id；只有在元素消失時才回退到座標。
- `box-adb record show` 會列印每個步驟附帶的 `wait` / `expect` guard。

---

## v0.2.0 — 2026-12-21

### 新功能
- **更輕量的統一工具集：** CLI 體積減少 40%（`2.7 MB`），安裝更快、開箱即用。
- **可直接取代 `adb` 和 `scrcpy`：** 保留現有指令與工作流程，並自動支援友善的裝置別名，無需再記長 serial。
- **跨平台螢幕鏡像：** 在 **macOS、Windows 和 Linux** 上完整鏡像並支援音訊——無需另裝 FFmpeg。
- **單機與多機控制更快：** 日常操作和多台手機並行執行都有明顯提升。
- **擴充 AI Agent 工具集：** MCP 工具由 25 個增至 **30 個**，新增無線配對、剪貼簿與裝置日誌。
- **新文件與遷移指南：** 新增 `adb` / `scrcpy` / `box-adb` 指令對照表（[`CLI_MATRIX.md`](../CLI_MATRIX.md)）與雙語 benchmark 表（[`BENCHMARK.md`](../BENCHMARK.md)）。

### 改進
- 截圖、UI 樹讀取、觸控/按鍵輸入與連線重連都有明顯加速（見 [`BENCHMARK.md`](../BENCHMARK.md)）。
- 提升穩定性與安全性，並讓舊版本裝置升級更順暢。
- 更新 `v0.2.0` 視覺素材以及 macOS、Linux、Windows 發佈包。

---

## v0.1.0 — 2026-12-20

### 新功能
- **`box-adb` 首個預覽版：** 在 CLI、AI Agent（MCP）與螢幕鏡像中快速控制 Android。
- **智慧 UI 控制與直接文字輸入：** 結構化 UI 樹、按節點 tap/swipe、原生 UTF-8 與越南語輸入（無 IME 問題）以及快速截圖。
- **裝置、應用與檔案管理：** 裝置別名、即時插拔偵測、雙向檔案傳輸、應用安裝/啟動/停止以及連接埠自動清理。
- **為 AI Agent 準備：** 初始 **25 個 MCP 工具**。
- **首批 macOS、Linux、Windows 版本與雙語文件。**
