# box-adb

**ADB, rewritten in Rust. Up to 483× faster.**

> Yes, the benchmark is unfair. So is waiting 3 seconds for a UI dump.

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `96 tests` · `483× best case`

[English](README.md) · [Tiếng Việt](README.vi.md)

![box-adb — We Rewrote ADB in Rust. Up to 483× Faster.](pr-images/box-adb-pr-1-benchmark_en.png)

## What is box-adb?

`box-adb` is a pure-Rust ADB client and device automation toolkit. It speaks the standard ADB protocol through the ADB server already running on your machine (`127.0.0.1:5037`) — it does not replace the daemon — and ships in four shapes: a Rust library, a host CLI, an MCP server for AI agents, and a screen mirror.

It is built for teams that drive real Android phones from a Mac: Pixel 5 (`redfin`, Android 14) and Galaxy Z Fold 3 (`q2q`, Android 15).

## Highlights

- **One core, three front ends** — the library, CLI and MCP server share the same behavior instead of growing separate commands.
- **Device aliases** — use `pixel5` / `zfold3` instead of long serials; serials still work for multi-device setups.
- **Structured UI** — snapshot the UI tree, find a node, then tap / swipe / long-press that node instead of guessing coordinates.
- **Direct text input** — Vietnamese with diacritics, emoji and mixed English–Vietnamese go in as UTF-8, without the Telex keyboard mangling them.
- **Fast screenshot** — 19.07 ms for a 720p frame.
- **Two-way files** — push, pull and list directories.
- **App management** — install, uninstall, launch and force-stop.
- **Tidy ADB sessions** — forwards and reverses clean themselves up when a session ends.
- **Logcat and Wi-Fi pairing** right in the CLI and MCP server.
- **Screen mirror** with input in `box-mirror`.
- **Device watcher** — the device list updates itself when phones are plugged in or removed.

## Benchmark

Measured on Pixel 5 over USB on 2026-12-20. Lower is better. Speedup = baseline ÷ box-adb; the baseline is `adb`, or `scrcpy` for session reconnect.

| Task | adb | scrcpy | box-adb | Speedup |
| :--- | ---: | ---: | ---: | ---: |
| UI tree snapshot | 3,035.4 ms | — | 9.14 ms | 332.1× |
| Screenshot | 1,004.8 ms | — | 19.07 ms | 52.7× |
| Shell `getprop` | 370.7 ms | — | 8.79 ms | 42.2× |
| Shell `uname -m` | 370.7 ms | — | 16.69 ms | 22.2× |
| Key event | 417.2 ms | — | 13.21 ms | 31.6× |
| Session reconnect | — | 4,170.9 ms | 8.63 ms | 483.3× |

**Up to 483× faster.** Across the six tasks the range is 22.2× to 483.3×.

The fine print: `adb` pays process startup on every command while `box-adb` keeps a warm session. That is the unfair part — and exactly what a user feels. The 483× figure is session reconnect against a cold `scrcpy` start; the remaining tasks range from 22.2× to 332.1×.

![Controversy & Fine Print — Why You’ll Still Pick 9 ms](pr-images/box-adb-pr-2-controversy_en.png)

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

Requirements: a recent Rust toolchain (the workspace uses edition 2024), a running ADB server, and an Android phone with USB debugging enabled.

```sh
git clone git@github.com:bizbox-asia/box-adb.git
cd box-adb
./scripts/build-box-adb-release.sh
```

Everyday commands:

```sh
# devices and aliases
./target/release/box-adb device devices
./target/release/box-adb device alias set pixel5 08101FDD4000BP
./target/release/box-adb device status pixel5

# apps and input
./target/release/box-adb device apps
./target/release/box-adb device launch com.instagram.barcelona pixel5
./target/release/box-adb device type "Xin chào 👋" pixel5

# files and UI
./target/release/box-adb device ls /sdcard/Download
./target/release/box-adb device pull /sdcard/Download/photo.jpg
./target/release/box-adb device install app.apk
./target/release/box-adb device dump-ui pixel5
./target/release/box-adb device find-text "Threads" pixel5
```

### From a release bundle

Each release archive contains one `box-adb` executable for its platform, with the Android ARM64 agent embedded. Extract the archive with its license files. Platform Tools supplies the ADB server.

```sh
./box-adb devices -l
./box-adb device --version
./box-adb device status pixel5
./box-adb mcp
./box-adb mirror --serial pixel5
```

Use `box-adb.exe` on Windows. Screen mirror works across macOS (VideoToolbox), Windows, and Linux (static OpenH264). ADB commands retain Platform Tools syntax, output, and exit status — and `-s <alias>` / `ANDROID_SERIAL=<alias>` resolve saved aliases automatically. For zero-friction migration, add `alias adb="box-adb"` and `alias scrcpy="box-adb mirror"` (or symlink `adb`/`scrcpy` to `box-adb`). Set `BOX_ADB_ADB_PATH` if the official ADB executable lives outside `PATH`. Connect an Android device with USB debugging enabled.

The OpenCode installer accepts `BOX_ADB_INSTALL_BINARY=/path/to/box-adb ./install-opencode-mcp.sh`. It installs the unified binary and compatibility links for the old command names. Existing aliases stay in `~/.config/box-remote/devices.conf`.

When upgrading a device that has an older Box agent running, close the legacy mirror and run `box-adb device upgrade-agent SERIAL_OR_ALIAS`. It hands off Android's UI automation session on the selected device.

Build a release with `./scripts/build-box-adb-release.sh macos-universal` or pass a Linux/Windows Rust target with its linker configured. The script builds Android DEX and JNI before the host executable and records their shared build ID.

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
BOX_ADB_INSTALL_BINARY="$PWD/target/release/box-adb" ./install-opencode-mcp.sh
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

- [`CLI_MATRIX.md`](CLI_MATRIX.md) — `adb` | `scrcpy` | `box-adb` CLI matrix, OS support & migration guide
- [`BENCHMARK.md`](BENCHMARK.md) — measured numbers and methods
- [`DEVICES.md`](DEVICES.md) — supported devices, aliases and apps
- [`ROADMAP_PLAN.md`](ROADMAP_PLAN.md) — feature roadmap
- [`TEST_CASES.md`](TEST_CASES.md) — test plan and cases

## Testing

```sh
cargo test --workspace --locked
```

See [TEST_CASES.md](TEST_CASES.md) for device tests and release acceptance checks.

## License

`box-adb` itself is copyright © Bizbox Asia.

The release uses Android SDK Platform Tools installed on the host. AOSP ADB and libusb licensing information applies to that separately obtained distribution. Component attributions are recorded in [NOTICE](NOTICE).
