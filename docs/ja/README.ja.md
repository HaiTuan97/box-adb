# box-adb

**ADB を Rust で再実装。最大 823× 高速化。**

> 確かにベンチマークは不公平です。UI ダンプに 2.4 秒待たされるのと同じくらい。

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× best case`

[English](../../README.md) · [Tiếng Việt](../vi/README.vi.md) · [简体中文](../zh-CN/README.zh-CN.md) · [繁體中文 (香港)](../zh-HK/README.zh-HK.md) · **日本語** · [한국어](../ko/README.ko.md) · [Русский](../ru/README.ru.md) · [Español](../es/README.es.md) · [Português](../pt-BR/README.pt-BR.md) · [Bahasa Indonesia](../id/README.id.md) · [Français](../fr/README.fr.md) · [Deutsch](../de/README.de.md) · [हिन्दी](../hi/README.hi.md) · [العربية](../ar/README.ar.md) · [ไทย](../th/README.th.md) · [Changelog](../CHANGELOG.md)

![box-adb — ADB を Rust で再実装。最大 823× 高速化。](../../pr-images/box-adb-pr-1-benchmark_jp.png)

## box-adb とは？

`box-adb` は純粋な Rust 製の ADB クライアントおよびデバイス自動化ツールキットです。マシン上で既に稼働している ADB サーバー（`127.0.0.1:5037`）経由で標準 ADB プロトコルを話し（デーモン自体は置き換えません）、Rust ライブラリ、ホスト CLI、AI エージェント向け MCP サーバー、画面ミラーリングの 4 つの形態で提供されます。

Mac から実機 Android スマートフォン（Pixel 5 `redfin` Android 14 / Galaxy Z Fold 3 `q2q` Android 15）を操作するチーム向けに設計されています。

## 主な特徴

- **1つのコア、3つのフロントエンド** — ライブラリ、CLI、MCP サーバーが同じ挙動を共有し、コマンドの乖離を防ぎます。
- **デバイスエイリアス** — 長いシリアル番号の代わりに `pixel5` / `zfold3` を使用可能（複数台構成ではシリアル番号もそのまま利用可）。
- **構造化 UI** — UI ツリーをスナップショットし、ノードを検索して座標推測なしでタップ / スワイプ / 長押しできます。
- **直接テキスト入力** — 声調記号付きのベトナム語、絵文字、英越混在テキストも UTF-8 として直接注入し、IME による文字化けを防ぎます。
- **高速スクリーンショット** — 720p フレームをキャッシュ時 1.51 ms（ライブ取得 14.97–67.78 ms）で取得。
- **双方向ファイル転送** — push、pull、ディレクトリ一覧表示。
- **アプリ管理** — インストール、アンインストール、起動、強制停止。
- **クリーンな ADB セッション** — セッション終了時に forward / reverse 設定を自動クリーンアップ。
- **Logcat と Wi-Fi ペアリング** — CLI と MCP サーバーから直接実行可能。
- **画面ミラーリング** — `box-mirror` による入力対応の画面ミラーリング。
- **デバイスウォッチャー** — 端末の抜き差しを検知してデバイス一覧を自動更新。

## ベンチマーク

2026-12-21 に **Galaxy Z Fold 3 (Android 15)** と **Pixel 5 (Android 14)** を USB 接続して実測。数値が小さいほど高速です。単体・2台並列の完全な計測表は [`BENCHMARK.md`](../BENCHMARK.md) · [`BENCHMARK.vi.md`](../vi/BENCHMARK.vi.md) をご覧ください。

| タスク | adb / scrcpy 5.1 | box-adb v0.2.0 | 高速化倍率 |
| :--- | ---: | ---: | ---: |
| 720p スクリーンショット (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| UI ツリースナップショット (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| セッション再接続 (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| タップ & キー入力 (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 2台並列：スクリーンショット | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 2台並列：10操作フルワークフロー | 4,179.16 ms | **44.48 ms** | **94.0×** |

単体操作で**最大 823× 高速化**、2台同時操作で **94× 高速化**（`4.18 s → 44.5 ms`）。

補足：`adb` はコマンドごとにプロセス起動コストが発生しますが、`box-adb` はウォームセッションを維持します。それが「不公平」な点であり、まさにユーザーが体感する違いです。

![議論と細則 — でもユーザーが感じるのは遅延だけ。](../../pr-images/box-adb-pr-2-controversy_jp.png)

## 機能比較

![機能比較 — adb vs scrcpy vs box-adb](../../pr-images/box-adb-pr-3-comparison_jp.png)

| 機能 | adb | scrcpy | box-adb |
| :--- | :---: | :---: | :---: |
| 画面ミラーリング + マウス/キーボード | 非対応 | 対応 | 対応 (`box-mirror`) |
| 構造化 UI ツリー | 限定的 (生 XML) | 非対応 | 対応 |
| UI ノードによる検索・タップ | 非対応 | 非対応 | 対応 |
| キーイベント | 対応 | 対応 | 対応 |
| スワイプ / 長押し | 対応 | 対応 | 対応 |
| Unicode・多言語テキスト入力 | 限定的 | 対応 (クリップボード) | 対応 |
| スクリーンショット | 対応 | 非対応 | 対応 |
| アプリ管理 (インストール / 削除 / 起動 / 停止) | 対応 | 限定的 (APK インストール) | 対応 |
| 双方向ファイル転送 | 対応 | 限定的 (APK D&D) | 対応 |
| ポートフォワード / リバース | 対応 | adb 経由 | 対応 |
| Logcat | 対応 | 非対応 | 対応 |
| Wi-Fi ペアリング | 対応 | adb 経由 | 対応 |
| デバイスエイリアス | 非対応 | 非対応 | 対応 |
| マルチデバイス制御 | 対応 (シリアル) | 対応 (シリアル) | 対応 (エイリアスまたはシリアル) |
| Agent API (MCP) | 非対応 | 非対応 | 対応 |

## プロジェクト構成

| Crate | 役割 |
| :--- | :--- |
| `box-adb` | ADB サーバー経由の ADB クライアント：shell、ファイル同期、forward/reverse、logcat、無線ペアリング、アプリ管理、デバイス監視、エイリアス |
| `box-device-proto` | ホストとデバイス常駐エージェント間で共有する制御プロトコル |
| `box-device-client` | デバイス常駐エージェント用のホストクライアント |
| `box-ui-tree` | UI 階層モデル、セレクタ、ADB UI ダンプパーサー |
| `box-device-agent` | Android デバイス側エージェント (JNI, cdylib) |
| `box-device-cli` | デバイス・アプリ・ファイル・文字入力・UI 検査用ホスト CLI |
| `box-mirror` | 入力・音声・macOS VideoToolbox デコード対応の画面ミラーリング |
| `box-device-mcp` | AI エージェントに 30 個のツールを公開する MCP サーバー |

## クイックスタート

### ワンライナーインストール (macOS / Linux / Windows)

最新リリースを自動ダウンロードし、SHA-256 を検証、`box-adb` + `box-mirror` をインストールしてシェル設定（`PATH`、デーモン高速化、`adb`/`scrcpy` エイリアス）とデーモン起動まで行います：

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

<details>
<summary>インストーラーオプション（バージョン固定、既存の adb/scrcpy エイリアス維持、オフライン導入、アンインストール）</summary>

```sh
# バージョン指定、または adb/scrcpy エイリアス追加をスキップ
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --version v0.2.0 --no-aliases

# ダウンロード済みアーカイブからのオフラインインストール
sh install.sh --from-file ./box-adb-0.2.0-macos-universal.tar.gz

# クリーンアンインストール
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --uninstall
```

</details>

### または AI エージェントにインストールさせる

Claude Code、OpenCode、Cursor、Codex、Antigravity に以下を貼り付けて実行してください：

```text
Install box-adb on my machine and wire up its MCP server:
1. Check my OS and run the official installer:
   - macOS / Linux: curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
   - Windows (PowerShell): irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
2. Verify installation with `box-adb --box-version` and list connected Android devices (`box-adb devices -l`).
3. Register `box-adb mcp` (stdio) in my active AI agent / MCP config if not already configured, and test it with `echo '{"jsonrpc":"2.0","id":1,"method":"initialize"}' | box-adb mcp`.
4. Report the installed version, connected devices (or remind me to enable USB Debugging if none are attached), and confirm MCP is ready.
```

### 日常的なコマンド

インストール後（Android 端末で USB デバッグを有効にしておきます）：

```sh
# デバイスとエイリアス
box-adb device devices
box-adb device alias set pixel5 08101FDD4000BP
box-adb device status pixel5

# アプリと入力
box-adb device apps
box-adb device launch com.instagram.barcelona pixel5
box-adb device type "Xin chào 👋" pixel5

# ファイルと UI
box-adb device ls /sdcard/Download
box-adb device pull /sdcard/Download/photo.jpg
box-adb device install app.apk
box-adb device dump-ui pixel5
box-adb device find-text "Threads" pixel5
```

### リリースアーカイブからの手動インストール

[GitHub Releases](https://github.com/bizbox-asia/box-adb/releases) からお使いの OS 用アーカイブをダウンロードします。各アーカイブには Android ARM64 エージェントを内蔵した `box-adb`（Windows は `box-adb.exe`、macOS は `box-mirror` 同梱）が含まれます。ライセンスファイルと一緒に展開してください。ADB サーバーは Platform Tools が提供します。

```sh
./box-adb devices -l
./box-adb --box-version
./box-adb device status pixel5
./box-adb mcp
./box-adb mirror --serial pixel5
```

Windows では `box-adb.exe` を使用します。画面ミラーリングは macOS (VideoToolbox)、Windows、Linux (静的 OpenH264) で動作します。ADB コマンドは Platform Tools の構文・出力・終了ステータスをそのまま維持し、`-s <alias>` / `ANDROID_SERIAL=<alias>` は保存済みエイリアスを自動解決します。シームレスに移行するには `alias adb="box-adb"` および `alias scrcpy="box-adb mirror"` を追加してください（または `adb`/`scrcpy` を `box-adb` へシンボリックリンク）。公式 `adb` が `PATH` 外にある場合は `BOX_ADB_ADB_PATH` を設定します。既存エイリアスは `~/.config/box-adb/devices.conf` に保存されます。

古い Box エージェントが動作している端末をアップグレードする場合は、旧ミラーウィンドウを閉じて `box-adb device upgrade-agent SERIAL_OR_ALIAS` を実行すると、対象端末の UI 自動化セッションを安全に引き継ぎます。

## MCP サーバー

MCP サーバーは **30 個のツール** を公開します：

- **Devices** (5): `box_device_list`, `box_device_status`, `box_device_pair`, `box_device_connect`, `box_device_disconnect`
- **UI** (7): `box_ui_snapshot`, `box_ui_find`, `box_ui_tap`, `box_key`, `box_text`, `box_swipe`, `box_long_press`
- **Screen** (2): `box_screenshot`, `box_screen`
- **Apps** (5): `box_device_apps`, `box_device_launch`, `box_device_force_stop`, `box_app_install`, `box_app_uninstall`
- **Files** (3): `box_fs_list`, `box_fs_pull`, `box_fs_push`
- **Shell & system** (5): `box_shell`, `box_shell_ro`, `box_intent`, `box_clipboard`, `box_logcat`
- **Ports** (3): `box_reverse_list`, `box_reverse_add`, `box_reverse_remove`

```sh
# stdio 経由で MCP サーバーを起動
box-adb mcp
```

## a2a との連携

[a2a](https://a2a.bizbox.asia) は、エージェントを実行するあらゆるマシンを1つのメッシュに統合します。`box-device-mcp` が稼働する Mac にスマートフォンを接続してメッシュに参加させれば、別ノード上のエージェントから `box_*` ツール経由で実機を操作できます。

```sh
curl -fsSL https://a2a.bizbox.asia/install.sh | sh
a2a init --name pixel5-mac --mode opencode --workspace .
a2a setup-mcp --target opencode
a2a serve --name pixel5-mac
```

別のマシンから実行：

```sh
a2a send pixel5-mac "snapshot the UI and tap the Like button"
```

ドキュメント：[a2a.bizbox.asia](https://a2a.bizbox.asia)

## ドキュメント

- [`CHANGELOG.md`](../CHANGELOG.md) — リリース履歴（[Tiếng Việt](../vi/CHANGELOG.vi.md)）
- [`CLI_MATRIX.md`](../CLI_MATRIX.md) — `adb` | `scrcpy` | `box-adb` CLI 対応表、OS サポート、移行ガイド（[Tiếng Việt](../vi/CLI_MATRIX.vi.md)）
- [`BENCHMARK.md`](../BENCHMARK.md) — バイリンガルベンチマーク数値（[Tiếng Việt](../vi/BENCHMARK.vi.md)）

## ライセンス

`box-adb` 本体の著作権は © Bizbox.asia に帰属します。

リリースではホストにインストールされた Android SDK Platform Tools を使用します。別途取得される同配布物には AOSP ADB および libusb のライセンスが適用されます。コンポーネントの帰属表記は [NOTICE](../../NOTICE) に記載されています。
