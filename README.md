# box-adb

**ADB, rewritten in Rust. Up to 823× faster.**

> Yes, the benchmark is unfair. So is waiting 2.4 seconds for a UI dump.

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× best case`

**English** · [Tiếng Việt](docs/vi/README.vi.md) · [简体中文](docs/zh-CN/README.zh-CN.md) · [繁體中文 (香港)](docs/zh-HK/README.zh-HK.md) · [日本語](docs/ja/README.ja.md) · [한국어](docs/ko/README.ko.md) · [Русский](docs/ru/README.ru.md) · [Español](docs/es/README.es.md) · [Português](docs/pt-BR/README.pt-BR.md) · [Bahasa Indonesia](docs/id/README.id.md) · [Français](docs/fr/README.fr.md) · [Deutsch](docs/de/README.de.md) · [हिन्दी](docs/hi/README.hi.md) · [العربية](docs/ar/README.ar.md) · [ไทย](docs/th/README.th.md) · [Changelog](docs/CHANGELOG.md)

![box-adb — We Rewrote ADB in Rust. Up to 823× Faster.](pr-images/box-adb-pr-1-benchmark_en.png)

## What is box-adb?

`box-adb` is a pure-Rust ADB client and device automation toolkit. It speaks the standard ADB protocol through the ADB server already running on your machine (`127.0.0.1:5037`) — it does not replace the daemon — and ships in four shapes: a Rust library, a host CLI, an MCP server for AI agents, and a screen mirror.

It is built for teams that drive real Android phones from a Mac: Pixel 5 (`redfin`, Android 14) and Galaxy Z Fold 3 (`q2q`, Android 15).

## Highlights

- **One core, three front ends** — the library, CLI and MCP server share the same behavior instead of growing separate commands.
- **Device aliases** — use `pixel5` / `zfold3` instead of long serials; serials still work for multi-device setups.
- **Structured UI** — snapshot the UI tree, find a node, then tap / swipe / long-press that node instead of guessing coordinates.
- **Direct text input** — Vietnamese with diacritics, emoji and mixed English–Vietnamese go in as UTF-8, without the Telex keyboard mangling them.
- **Fast screenshot** — 1.51 ms cached (14.97–67.78 ms live) for a 720p frame.
- **Two-way files** — push, pull and list directories.
- **App management** — install, uninstall, launch and force-stop.
- **Tidy ADB sessions** — forwards and reverses clean themselves up when a session ends.
- **Logcat and Wi-Fi pairing** right in the CLI and MCP server.
- **Screen mirror** with input in `box-mirror`.
- **Device watcher** — the device list updates itself when phones are plugged in or removed.

## Released features

![box-adb — Turn AI into your hands-free Android Assistant (31 skills)](pr-images/box-adb-pr-4-mcp-wide_en.png)

> **Why teams switch from `adb` + `scrcpy`:** one warm Rust toolkit replaces slow process spawns, brittle coordinate taps, and separate mirroring/agent scripts. Full checklist: [`FEATURES.md`](docs/FEATURES.md) · [`FEATURES.vi.md`](docs/vi/FEATURES.vi.md).

- **Sub-4 ms UI & 1.5 ms frames** — resident daemon + shared-memory screenshots (`dump-ui`, `find-text`, `tap-text`) with automatic `uiautomator`/ADB fallback when an agent isn't installed.
- **Tap by meaning, not coordinates** — `tap-text` finds & taps in one round-trip; `record` / `replay` re-resolves UI targets semantically with composite identity (`id` + `text`/`desc`) and `wait` / `expect` guards so flows don't break when layouts shift.
- **Flawless Vietnamese & emoji input** — direct UTF-8 injection (`tap`, `swipe`, `long-press`, `key`, clipboard) with zero Telex keyboard mangling.
- **Zero-fork drop-in CLI** — `init zsh|bash|powershell`, friendly aliases (`pixel5`, `zfold3`), multi-device targeting (`-s`, `-d`, `-e`), wireless pairing, direct USB discovery, `push`/`pull`/`ls`, `install` (`-r -t -d -g -l`), `upgrade-agent`.
- **Built-in `box-mirror`** — low-latency video + audio + mouse/keyboard + two-way clipboard + `-r` recording + custom keymaps (`-S`, `-w`, `-t`, `--max-fps`) across macOS, Linux, and Windows.
- **AI-agent native (30 MCP tools)** — stdio JSON-RPC server with multi-device `serial` routing and `BOX_REMOTE_READ_ONLY_SHELL` safety lock.

## Benchmark

Measured live over USB on **Galaxy Z Fold 3 (Android 15)** and **Pixel 5 (Android 14)** on 2026-12-21. Lower is better. Full single-device and dual-device tables: [`BENCHMARK.md`](docs/BENCHMARK.md) · [`BENCHMARK.vi.md`](docs/vi/BENCHMARK.vi.md).

| Task | adb / scrcpy 5.1 | box-adb v0.2.0 | Speedup |
| :--- | ---: | ---: | ---: |
| 720p screenshot (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| UI tree snapshot (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| Session reconnect (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| Tap & key input (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 2 phones in parallel: screenshot | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 2 phones in parallel: full 10-op workflow | 4,179.16 ms | **44.48 ms** | **94.0×** |

**Up to 823× faster** on single-device operations, and **94× faster** driving both phones simultaneously (`4.18 s → 44.5 ms`).

The fine print: `adb` pays process startup on every command while `box-adb` keeps a warm session. That is the unfair part — and exactly what a user feels.

![Controversy & Fine Print — Users Still Feel the Lag](pr-images/box-adb-pr-2-controversy_en.png)

## Feature comparison

![Feature comparison — adb vs scrcpy vs box-adb](pr-images/box-adb-pr-3-comparison_en.png)

| Feature | adb | scrcpy | box-adb |
| :--- | :---: | :---: | :---: |
| Screen mirroring + mouse/keyboard | No | Yes | Yes (`box-mirror`) |
| Structured UI tree | Limited (raw XML) | No | Yes |
| Find and tap by UI node | No | No | Yes |
| Key events | Yes | Yes | Yes |
| Swipe / long press | Yes | Yes | Yes |
| Unicode and Vietnamese text input | Limited | Yes (clipboard) | Yes |
| Screenshot | Yes | No | Yes |
| App management (install / uninstall / launch / stop) | Yes | Limited (APK install) | Yes |
| Two-way file transfer | Yes | Limited (APK drag & drop) | Yes |
| Port forward / reverse | Yes | Via adb | Yes |
| Logcat | Yes | No | Yes |
| Wi-Fi pairing | Yes | Via adb | Yes |
| Device aliases | No | No | Yes |
| Multi-device control | Yes (serial) | Yes (serial) | Yes (alias or serial) |
| Agent API (MCP) | No | No | Yes |

## Project layout

| Crate | What it does |
| :--- | :--- |
| `box-adb` | ADB client over the ADB server: shell, file sync, forward/reverse, logcat, wireless pairing, app install, device watcher, aliases |
| `box-device-proto` | Control protocol shared by the host and the on-device agent |
| `box-device-client` | Host client for the on-device agent |
| `box-ui-tree` | UI hierarchy model, selectors and ADB UI dump parsing |
| `box-device-agent` | On-device Android agent (JNI, cdylib) |
| `box-device-cli` | Host CLI for devices, apps, files, text input and UI inspection |
| `box-mirror` | Screen mirror with input, audio and macOS VideoToolbox decode |
| `box-device-mcp` | MCP server exposing 30 tools to AI agents |

## Quick start

### One-line install (macOS, Linux & Windows)

Automatically downloads the latest release, verifies SHA-256, installs `box-adb` + `box-mirror`, configures your shell (`PATH`, daemon acceleration, `adb`/`scrcpy` aliases), and starts the daemon:

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

<details>
<summary>Installer options (pin version, keep original adb/scrcpy aliases, offline archive, uninstall)</summary>

```sh
# Pin a version or skip adding adb/scrcpy aliases
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --version v0.2.0 --no-aliases

# Offline install from a downloaded release archive
sh install.sh --from-file ./box-adb-0.2.0-macos-universal.tar.gz

# Uninstall cleanly
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --uninstall
```

</details>

### Or let your AI Agent install it

Copy and paste this prompt into Claude Code, OpenCode, Cursor, Codex, or Antigravity:

```text
Install box-adb on my machine and wire up its MCP server:
1. Check my OS and run the official installer:
   - macOS / Linux: curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
   - Windows (PowerShell): irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
2. Verify installation with `box-adb --box-version` and list connected Android devices (`box-adb devices -l`).
3. Register `box-adb mcp` (stdio) in my active AI agent / MCP config if not already configured, and test it with `echo '{"jsonrpc":"2.0","id":1,"method":"initialize"}' | box-adb mcp`.
4. Report the installed version, connected devices (or remind me to enable USB Debugging if none are attached), and confirm MCP is ready.
```

### Everyday commands

Once installed (with USB debugging enabled on your Android phone):

```sh
# devices and aliases
box-adb device devices
box-adb device alias set pixel5 08101FDD4000BP
box-adb device status pixel5

# apps and input
box-adb device apps
box-adb device launch com.instagram.barcelona pixel5
box-adb device type "Xin chào 👋" pixel5

# files and UI
box-adb device ls /sdcard/Download
box-adb device pull /sdcard/Download/photo.jpg
box-adb device install app.apk
box-adb device dump-ui pixel5
box-adb device find-text "Threads" pixel5
```

### Manual install from a release archive

Download the archive for your OS from [GitHub Releases](https://github.com/bizbox-asia/box-adb/releases). Each archive contains `box-adb` (`box-adb.exe` on Windows) with the Android ARM64 agent embedded (plus `box-mirror` on macOS). Extract it alongside its license files. Platform Tools supplies the ADB server.

```sh
./box-adb devices -l
./box-adb --box-version
./box-adb device status pixel5
./box-adb mcp
./box-adb mirror --serial pixel5
```

Use `box-adb.exe` on Windows. Screen mirror works across macOS (VideoToolbox), Windows, and Linux (static OpenH264). ADB commands retain Platform Tools syntax, output, and exit status — and `-s <alias>` / `ANDROID_SERIAL=<alias>` resolve saved aliases automatically. For zero-friction migration, add `alias adb="box-adb"` and `alias scrcpy="box-adb mirror"` (or symlink `adb`/`scrcpy` to `box-adb`). Set `BOX_ADB_ADB_PATH` if the official ADB executable lives outside `PATH`. Existing aliases stay in `~/.config/box-adb/devices.conf`.

When upgrading a device that has an older Box agent running, close the legacy mirror and run `box-adb device upgrade-agent SERIAL_OR_ALIAS`. It hands off Android's UI automation session on the selected device.

## MCP server

The MCP server exposes **30 tools**:

- **Devices** (5): `box_device_list`, `box_device_status`, `box_device_pair`, `box_device_connect`, `box_device_disconnect`
- **UI** (7): `box_ui_snapshot`, `box_ui_find`, `box_ui_tap`, `box_key`, `box_text`, `box_swipe`, `box_long_press`
- **Screen** (2): `box_screenshot`, `box_screen`
- **Apps** (5): `box_device_apps`, `box_device_launch`, `box_device_force_stop`, `box_app_install`, `box_app_uninstall`
- **Files** (3): `box_fs_list`, `box_fs_pull`, `box_fs_push`
- **Shell & system** (5): `box_shell`, `box_shell_ro`, `box_intent`, `box_clipboard`, `box_logcat`
- **Ports** (3): `box_reverse_list`, `box_reverse_add`, `box_reverse_remove`

```sh
# Start MCP server over stdio
box-adb mcp
```

## Using with a2a

[a2a](https://a2a.bizbox.asia) turns every machine running your agents into one mesh. Keep the phone plugged into the Mac that runs `box-device-mcp`, join that machine to the mesh, and an agent on any other node can drive the device through the `box_*` tools.

```sh
curl -fsSL https://a2a.bizbox.asia/install.sh | sh
a2a init --name pixel5-mac --mode opencode --workspace .
a2a setup-mcp --target opencode
a2a serve --name pixel5-mac
```

From another machine:

```sh
a2a send pixel5-mac "snapshot the UI and tap the Like button"
```

Docs: [a2a.bizbox.asia](https://a2a.bizbox.asia)

## Documentation

- [`FEATURES.md`](docs/FEATURES.md) — feature checklist & status ([Tiếng Việt](docs/vi/FEATURES.vi.md))
- [`CHANGELOG.md`](docs/CHANGELOG.md) — release history ([Tiếng Việt](docs/vi/CHANGELOG.vi.md))
- [`CLI_MATRIX.md`](docs/CLI_MATRIX.md) — `adb` | `scrcpy` | `box-adb` CLI matrix, OS support & migration guide ([Tiếng Việt](docs/vi/CLI_MATRIX.vi.md))
- [`BENCHMARK.md`](docs/BENCHMARK.md) — bilingual benchmark numbers ([Tiếng Việt](docs/vi/BENCHMARK.vi.md))

## License

`box-adb` itself is copyright © Bizbox.asia.

The release uses Android SDK Platform Tools installed on the host. AOSP ADB and libusb licensing information applies to that separately obtained distribution. Component attributions are recorded in [NOTICE](NOTICE).
