# `box-adb` v0.2.0 CLI Matrix & Migration Guide (`adb` / `scrcpy` → `box-adb`)

[English](CLI_MATRIX.md) · [Tiếng Việt](vi/CLI_MATRIX.vi.md)

A practical command matrix for switching from **`adb`** and **`scrcpy`** to **`box-adb v0.2.0`** across **macOS**, **Linux**, and **Windows**.

---

## 1. OS Support Matrix

| Capability | Command | macOS (`universal`) | Linux (`x86_64`) | Windows (`x86_64`) | Notes |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **Platform Tools `adb` pass-through** | `box-adb <adb-args>` | ✅ | ✅ | ✅ | Uses `adb` on `PATH` or `BOX_ADB_ADB_PATH`; auto-resolves `-s <alias>` & `-H`/`-P`/`-L` |
| **Fast Device CLI** | `box-adb device <cmd>` | ✅ | ✅ | ✅ | Lightweight `2.7 MB` CLI with embedded ARM64 Android agent |
| **Resident Host Daemon** | `box-adb daemon [start\|stop\|status]` | ✅ | ✅ | ✅ | Keeps warm per-device sessions & live device list in RAM |
| **Zero-Fork Shell Integration** | `box-adb init <zsh\|bash\|powershell>` | ✅ | ✅ | ✅ | Routes `box-adb` CLI commands straight to the daemon (~1–12 ms) |
| **Direct USB Discovery** | `box-adb device --direct-usb devices` | ✅ | ✅ | ✅ | Lists USB Android devices directly without Platform Tools ADB server |
| **MCP Server (30 AI tools)** | `box-adb mcp` | ✅ | ✅ | ✅ | JSON-RPC over stdio (`--help` supported); multi-device via `serial` |
| **Device Aliases** | `box-adb device alias ...` | ✅ | ✅ | ✅ | Stored in `~/.config/box-adb/devices.conf` (`%USERPROFILE%` on Windows) |
| **Cross-OS Screen Mirror + Audio** | `box-adb mirror [opts]` | ✅ | ✅ | ✅ | Launches sibling `box-mirror` (`BOX_ADB_MIRROR_PATH`), zero external FFmpeg |
| **Box Help, Version & Agent ID** | `box-adb --box-help`, `--box-version`, `agent-info` | ✅ | ✅ | ✅ | Works even without Platform Tools `adb` installed |

---

## 2. Drop-in Adapter Setup (`adb` & `scrcpy` Users)

**5-Second Rule of Thumb:**
- Keep `adb` muscle memory: `box-adb <any-adb-cmd>` passes straight through to Platform Tools `adb`, and `box-adb -s <alias>` automatically resolves aliases from `devices.conf`.
- Use `box-adb device [-s <target>] <cmd>` for fast automation: ~`1.2 ms` tap/key, `3.8–12.6 ms` UI nodes (`dump-ui`, `find-text`), UTF-8/Vietnamese `type`, `1.5 ms` cached (`15–68 ms` live) 720p `screenshot`, `clipboard`, and parallel multi-device runs (`44.5 ms` for 10 ops across 2 phones).
- Use `box-adb mirror` on **macOS, Linux, and Windows** as your `scrcpy` replacement (`-s`, `-d`, `-e`, `-S`, `-w`, `-t`, `-Sw`, `-m`, `--max-fps`, `--always-on-top`, `--window-title`, `--no-audio`, `--no-audio-playback`, `-r`, `--keymap`).

- **macOS / Linux (`zsh` / `bash`):**
  ```sh
  # Interactive shell drop-in aliases + zero-fork daemon acceleration (~1–12 ms):
  alias adb="box-adb"
  alias scrcpy="box-adb mirror"
  eval "$(box-adb init zsh)"     # or `eval "$(box-adb init bash)"`

  # Optional: symlink `adb` and `scrcpy` for non-interactive scripts/CI
  # (self-skipping on PATH — BOX_ADB_ADB_PATH is only needed if Platform Tools `adb` is not on PATH):
  ln -sf /path/to/box-adb ~/bin/adb
  ln -sf /path/to/box-adb ~/bin/scrcpy
  ```
- **Windows (PowerShell):**
  ```powershell
  # Drop-in aliases + zero-fork PowerShell acceleration:
  Set-Alias adb box-adb.exe
  function scrcpy { box-adb.exe mirror @args }
  box-adb.exe init powershell | Invoke-Expression
  ```
- **Multi-call & sibling binaries:** `box-adb` stays lightweight (`2.7 MB`, zero GUI/GPU frameworks) and launches sibling `box-mirror` (`box-mirror.exe` on Windows) for `mirror`/`scrcpy`. Symlinking or copying `box-adb` as `scrcpy`, `box-mirror`, `box-device-cli`, or `box-device-mcp` selects that mode automatically.

---

## 3. Command Matrix: `adb` | `scrcpy` | `box-adb`

> Replace `[target]` with a device **serial** (`08101FDD4000BP`) or **alias** (`pixel5`, `zfold3`), either at the end or via `-s <target>` / `--serial=<target>` (`box-adb -s pixel5 device apps`). Prefer `-s <target>` when multiple devices are connected or when omitting optional middle arguments (`apps`, `ls`, `pull`, `screenshot`). Run `box-adb device <cmd> --help` for any subcommand's exact flags.

### A. Devices, Aliases, Daemon & Wireless Setup

| Task | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| List devices | `adb devices -l` | — | `box-adb devices -l`, `box-adb device devices` (~1.4 ms), or `box-adb device --direct-usb devices` (no ADB server) |
| Set / remove / list alias | ❌ (manual env vars) | ❌ | `box-adb device alias set pixel5 08101FDD4000BP`<br>`box-adb device alias remove pixel5`<br>`box-adb device alias list` |
| Manage host daemon | `adb start-server` / `kill-server` | — | `box-adb daemon start\|stop\|status` |
| Enable zero-fork shell hook | ❌ | ❌ | `eval "$(box-adb init zsh)"` / `bash` / `powershell` |
| Target custom ADB server | `adb -H <host> -P <port> ...` | Via `ADB_SERVER_SOCKET` | `box-adb -H <host> -P <port> ...` or `-L <socket>` |
| Device info + Wi-Fi IP | `adb -s <ser> shell getprop ...` | — | `box-adb -s <target> device status` |
| Wireless pair (Android 11+) | `adb pair <ip:port> <code>` | — | `box-adb device pair <ip:port> <code>` |
| Wireless connect / disconnect | `adb connect <ip:port>` | `scrcpy --tcpip` | `box-adb device connect <ip:port>`<br>`box-adb device disconnect <ip:port>` |
| Wireless mode toggle | `adb tcpip [port]` / `adb usb` | `scrcpy --tcpip` | `box-adb tcpip [port]`<br>`box-adb usb` (native with a running TCP ADB server; Platform Tools can start a local server or handle a Unix server socket) |
| Agent build ID / upgrade | ❌ | ❌ | `box-adb agent-info`<br>`box-adb device upgrade-agent <target>` |

### B. UI Inspection & Input (Fast Agent vs `adb` / `scrcpy`)

| Task | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| Dump interactive UI nodes | `adb shell uiautomator dump && cat ...` (2,185–2,418 ms) | ❌ | `box-adb -s <target> device dump-ui` (3.8–12.6 ms) |
| Find UI node by text/desc | ❌ (manual XML grep) | ❌ | `box-adb -s <target> device find-text "<query>"` |
| Tap coordinates | `adb shell input tap <x> <y>` (97–173 ms) | Mouse click | `box-adb -s <target> device tap <x> <y>` (~1.2 ms) |
| Long-press | `adb shell input swipe x y x y 600` | Mouse hold | `box-adb -s <target> device long-press <x> <y> [ms]` |
| Swipe | `adb shell input swipe x1 y1 x2 y2 ms` | Mouse drag | `box-adb -s <target> device swipe <x1> <y1> <x2> <y2> [ms]` |
| Key event | `adb shell input keyevent <code>` (105–172 ms) | Keyboard | `box-adb -s <target> device key <keycode>` (~1.2 ms) |
| Type UTF-8 / Vietnamese / Emoji | `adb shell input text ...` (ASCII only) | Paste via clipboard | `box-adb -s <target> device type "Xin chào 👋" [--clear] [--no-paste]` |
| Read / write clipboard | ❌ | Host sync only | `box-adb -s <target> device clipboard get`<br>`box-adb -s <target> device clipboard set "text" [--paste]` |

### C. Screen & Cross-OS Mirroring

| Task | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| Screenshot (720p fast JPEG; Quick Bar **Shot** saves PNG) | `adb exec-out screencap -p > out.png` (546–1,243 ms) | ❌ | `box-adb -s <target> device screenshot [path] [max_size]` (1.5 ms cached / 15–68 ms live) |
| Display power (`on` / `off` / `wake`) | `adb shell input keyevent 223/224` | `scrcpy -S` (screen off) | `box-adb -s <target> device screen <on\|off\|wake>` |
| Live screen mirror (macOS / Linux / Windows) | ❌ | `scrcpy -s <ser>` | `box-adb mirror` or `box-adb mirror -s pixel5` |
| Select single USB / TCP device | `adb -d` / `adb -e` | `scrcpy -d` / `scrcpy -e` | `box-adb mirror -d` / `box-adb mirror -e` |
| Mirror with screen off + stay awake + touches | ❌ | `scrcpy -Sw -t` | `box-adb mirror -Sw -t [target]` (`--screen-off --stay-awake --show-touches`) |
| Mirror size, FPS, title, always-on-top | ❌ | `scrcpy -m 1280 --max-fps 60 --always-on-top` | `box-adb mirror -m 1280 --max-fps 60 --always-on-top --window-title "Pixel 5"` |
| Mirror audio control | ❌ | `scrcpy --no-audio` / `--no-audio-playback` | `box-adb mirror --no-audio` / `--no-audio-playback` |
| Record H.264 stream / gaming keymap | ❌ | `scrcpy -r out.mp4` | `box-adb mirror -r out.h264 --keymap game.cfg` |

### D. Apps, Shell & Logs

| Task | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| List 3rd-party apps | `adb shell pm list packages -3` | — | `box-adb -s <target> device apps [filter]` |
| Launch app | `adb shell monkey -p <pkg> ...` | `scrcpy --start-app=<pkg>` | `box-adb -s <target> device launch <pkg>` |
| Force-stop app | `adb shell am force-stop <pkg>` | — | `box-adb -s <target> device force-stop <pkg>` (or `stop`) |
| Install APK (with flags) | `adb install -r -d -g app.apk` | Drag & drop APK | `box-adb -s <target> device install [-r\|-t\|-d\|-g\|-l] <apk>` |
| Uninstall package | `adb uninstall [-k] <pkg>` | ❌ | `box-adb -s <target> device uninstall [-k] <pkg> --yes` |
| Run shell command | `adb shell "<cmd>"` | ❌ | `box-adb -s pixel5 shell "<cmd>"` or `box-adb -s pixel5 device shell "<cmd>"` |
| Recent logcat | `adb logcat -d -t 50` | ❌ | `box-adb -s <target> device logcat [filter] [-d] [-t N\|--lines N]` |

### E. Files, Ports, Multi-Device & AI Agent

| Task | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| List remote dir | `adb shell ls -la <path>` | ❌ | `box-adb -s <target> device ls [remote_path]` |
| Pull / Push file | `adb pull <remote> [local]`<br>`adb push <local> <remote>` | Push APK/files via drag & drop | `box-adb -s <target> device pull <remote> [local]`<br>`box-adb -s <target> device push <local> <remote>` |
| Forward ports | `adb forward [--no-rebind] <local> <remote>`<br>`adb forward --list`<br>`adb forward --remove <local>` / `--remove-all` | Via `adb` | `box-adb -s <target> device forward [--no-rebind] <local> <remote>`<br>`box-adb -s <target> device forward --list` (or `forwards`)<br>`box-adb -s <target> device forward --remove <local>` / `--remove-all` (or `kill-forward`) |
| Reverse ports | `adb reverse [--no-rebind] <remote> <local>`<br>`adb reverse --list`<br>`adb reverse --remove <remote>` / `--remove-all` | Via `adb` | `box-adb -s <target> device reverse [--no-rebind] <remote> <local>`<br>`box-adb -s <target> device reverse --list` (or `reverses`)<br>`box-adb -s <target> device reverse --remove <remote>` / `--remove-all` (or `kill-reverse`) |
| Drive 2+ phones in parallel | Multiple `adb -s <ser>` processes (4.18 s / 10 ops) | Separate windows | Concurrent `box-adb -s pixel5 ...` & `box-adb -s zfold3 ...` via daemon (44.5 ms / 10 ops) |
| AI Agent MCP Server | ❌ | ❌ | `box-adb mcp` (30 tools over stdio, multi-device `serial` support) |

---

## 4. `scrcpy` Shortcut Cheat Sheet for `box-adb mirror` (macOS / Linux / Windows)

> On **macOS**, shortcuts use **`Option`** and **`Cmd`**. On **Linux & Windows**, use **`Alt`** and **`Ctrl`** (with **`Alt+F4`** to close cleanly).

| Action | `scrcpy` | `box-adb mirror` |
| :--- | :--- | :--- |
| Turn device screen off | `Alt+O` | `Option+O` (macOS) / `Alt+O` (Linux/Win) or Quick Bar **Screen-Off** |
| Turn device screen on | `Alt+Shift+O` | `Option+Shift+O` / `Alt+Shift+O` |
| Home / Back / App Switch | `Alt+H` / `Alt+B` / `Alt+S`<br>Middle-click / Right-click | `Option/Alt + H / B / S`<br>Middle-click (Home) · Right-click (Back or Wake) |
| Power / Volume Up & Down | `Alt+P` / `Alt+Up` / `Alt+Down` | `Option/Alt + P / Up / Down` |
| Save screenshot | — | Quick Bar **Shot** (`screenshot.png`) |
| Expand / collapse notifications | `Alt+N` / `Alt+Shift+N` | `Option/Alt + N` / `Shift+N` |
| Copy / Cut / Paste clipboard | `Cmd/Ctrl + C / X / V` | `Cmd/Ctrl + C / X / V` (or `Option+V` on macOS; synced with host clipboard) |
| App shortcuts (Select All, Undo/Redo) | `Cmd/Ctrl + A / Z / Shift+Z` | `Cmd/Ctrl + A / Z / Shift+Z` |
| Close mirror window cleanly | `Cmd+Q` / `Cmd+W` / `Alt+F4` | `Cmd+Q` / `Cmd+W` (macOS) · `Alt+F4` (Linux/Win) — restores screen & settings |
| Pinch-to-zoom | `Ctrl+Drag` | `Ctrl+Drag` or `Option/Alt+Drag` |
| Reload keymap file | — | `Option+R` / `Alt+R` |
