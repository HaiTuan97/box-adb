# Changelog

[English](CHANGELOG.md) · [Tiếng Việt](vi/CHANGELOG.vi.md) · [简体中文](zh-CN/CHANGELOG.cn.md) · [繁體中文](zh-HK/CHANGELOG.hk.md) · [日本語](ja/CHANGELOG.jp.md) · [Русский](ru/CHANGELOG.ru.md)

---

## Unreleased

### What's New
- **Live on-device UI search:** `box-adb device find-text <query>` now reads the current accessibility tree through `findUiNodeJson` instead of a cached snapshot, and `tap-text <query>` finds a node and taps its center in one agent connection.
- **Guarded replay:** recorded steps can carry `wait` / `expect` conditions with timeout and poll interval. A `wait` timeout skips the action; a failed `expect` is reported without retrying the action.
- **Replay metrics:** the replay summary now reports polls, wait time and wait/expect outcomes, in text and `--json`.
- **Fresh UI dumps:** `box-adb device dump-ui --refresh` forces a fresh accessibility tree.

### Improvements
- Semantic replay prefers composite identity (id + text/description) over shared container ids such as `android:id/title`, and falls back to coordinates only when the element is gone.
- `box-adb record show` prints the `wait` / `expect` guards attached to each step.

---

## v0.2.0 — 2026-12-21

### What's New
- **Lighter, unified toolkit:** Reduced CLI footprint by 40% (`2.7 MB`) for faster setup and out-of-the-box use.
- **Drop-in replacement for `adb` and `scrcpy`:** Keep your existing commands and workflow, with automatic support for friendly device aliases instead of long serial IDs.
- **Cross-platform screen mirroring:** Full mirroring with audio across **macOS, Windows, and Linux** — no external FFmpeg installation required.
- **Faster single- and multi-device control:** Major responsiveness gains for everyday actions as well as parallel runs across multiple phones.
- **Expanded AI Agent toolkit:** Grew from 25 to **30 MCP tools**, adding wireless setup, clipboard access, and device logs.
- **New docs & migration guides:** Added the `adb` / `scrcpy` / `box-adb` command matrix ([`CLI_MATRIX.md`](CLI_MATRIX.md)) and bilingual benchmark tables ([`BENCHMARK.md`](BENCHMARK.md)).

### Improvements
- Significant speedups across screenshots, UI tree inspection, touch/key input, and session reconnects (see [`BENCHMARK.md`](BENCHMARK.md)).
- General stability, security, and smoother upgrades for devices running an earlier version.
- Refreshed `v0.2.0` visuals and updated release packages for macOS, Linux, and Windows.

---

## v0.1.0 — 2026-12-20

### What's New
- **Initial preview release of `box-adb`:** Fast Android control across CLI, AI Agent (MCP), and screen mirroring.
- **Smart UI control & direct text input:** Structured UI tree inspection, tap/swipe by node, native UTF-8 and Vietnamese typing without IME issues, and fast screenshots.
- **Device, app, and file management:** Friendly device aliases, live plug/unplug detection, two-way file transfer, app install/launch/stop, and automatic port cleanup.
- **AI Agent ready:** Initial set of **25 MCP tools**.
- **Initial builds & bilingual docs** for macOS, Linux, and Windows.
