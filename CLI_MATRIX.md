# `box-adb` CLI Matrix & Migration Guide (`adb` / `scrcpy` → `box-adb`)

A practical command matrix for switching from **`adb`** and **`scrcpy`** to **`box-adb`**, including per-OS support across **macOS**, **Linux**, and **Windows**.

---

## 1. OS Support Matrix

| Capability | Command | macOS (`universal`) | Linux (`x86_64`) | Windows (`x86_64`) | Notes |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **Platform Tools `adb` pass-through** | `box-adb <adb-args>` | ✅ | ✅ | ✅ | Uses `adb` on `PATH` or `BOX_ADB_ADB_PATH` |
| **Fast Device CLI** | `box-adb device <cmd>` | ✅ | ✅ | ✅ | Embedded ARM64 Android agent |
| **MCP Server (30 tools)** | `box-adb mcp` | ✅ | ✅ | ✅ | JSON-RPC over stdio (`--help` supported) |
| **Device Aliases** | `box-adb device alias ...` | ✅ | ✅ | ✅ | Stored in `~/.config/box-remote/devices.conf` (`%USERPROFILE%` on Windows) |
| **Screen Mirror + Audio + Keymap** | `box-adb mirror [opts]` | ✅ | ✅ | ✅ | Apple VideoToolbox (macOS) / static OpenH264 (Linux & Windows) + `minifb` + `cpal` + `arboard` |
| **Box Help & Version** | `box-adb --box-help`, `box-adb --box-version` | ✅ | ✅ | ✅ | Works even without Platform Tools `adb` installed |

---

## 2. Drop-in Adapter Setup (`adb` & `scrcpy` Users)

**5-Second Rule of Thumb:**
- Keep `adb` muscle memory: `box-adb <any-adb-cmd>` (passes straight through to Platform Tools `adb`, and `box-adb -s <alias>` automatically resolves aliases from `devices.conf`!).
- Use `box-adb device [-s <target>] <cmd>` for Box superpowers: aliases, ~9 ms UI nodes (`dump-ui`, `find-text`), UTF-8/Vietnamese `type`, ~19 ms `screenshot`, `tap`/`swipe`/`long-press`, `clipboard`.
- Use `box-adb mirror` on macOS, Linux, and Windows as your `scrcpy` replacement (supports `-s`, `-d`, `-e`, `-S`, `-w`, `-t`, `-Sw`, `-m`, `--max-fps`, `--always-on-top`, `--window-title`, `--no-audio-playback`, `-r`).

- **macOS / Linux:**
  ```sh
  # Interactive shell aliases (zero command changes):
  alias adb="box-adb"
  alias scrcpy="box-adb mirror"   # macOS

  # Or for scripts/automation too, symlink `adb` and `scrcpy` to `box-adb`:
  export BOX_ADB_ADB_PATH="/path/to/platform-tools/adb"
  ln -sf /path/to/box-adb ~/bin/adb
  ln -sf /path/to/box-adb ~/bin/scrcpy   # macOS
  ```
- **Windows (PowerShell):**
  ```powershell
  $env:BOX_ADB_ADB_PATH = (Get-Command adb.exe).Source
  # Use `box-adb.exe` directly or alias in your PowerShell profile:
  Set-Alias adb box-adb.exe
  ```
- **Multi-call binary names:** Symlinking/copying `box-adb` as `scrcpy`, `box-mirror`, `box-device-cli`, or `box-device-mcp` automatically selects that mode (`./install-opencode-mcp.sh` sets these up on Unix).

---

## 3. Command Matrix: `adb` | `scrcpy` | `box-adb`

> Replace `[target]` with a device **serial** (`08101FDD4000BP`) or **alias** (`pixel5`), either at the end or via `-s <target>` / `--serial=<target>` (`box-adb -s pixel5 device apps`). Prefer `-s <target>` whenever omitting optional middle arguments (such as `apps`, `ls`, `pull`, `screenshot`). When only one device is online, `[target]` is optional. Run `box-adb device <cmd> --help` for any subcommand's exact flags.

### A. Devices, Aliases & Wireless Setup

| Task | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| List devices | `adb devices -l` | — | `box-adb devices -l` or `box-adb device devices` |
| Set / remove / list alias | ❌ (manual env vars) | ❌ | `box-adb device alias set pixel5 08101FDD4000BP`<br>`box-adb device alias remove pixel5`<br>`box-adb device alias list` |
| Device info + Wi-Fi IP | `adb -s <ser> shell getprop ...` | — | `box-adb device status [target]` |
| Wireless pair (Android 11+) | `adb pair <ip:port> <code>` | — | `box-adb device pair <ip:port> <code>` |
| Wireless connect / disconnect | `adb connect <ip:port>` | `scrcpy --tcpip` | `box-adb device connect <ip:port>`<br>`box-adb device disconnect <ip:port>` |
| Upgrade on-device agent | ❌ | ❌ | `box-adb device upgrade-agent <target>` |

### B. UI Inspection & Input (Fast Agent vs `adb` / `scrcpy`)

| Task | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| Dump interactive UI nodes | `adb shell uiautomator dump && adb shell cat ...` (~3,035 ms) | ❌ | `box-adb device dump-ui [target]` (~9 ms via agent) |
| Find UI node by text/desc | ❌ (manual XML grep) | ❌ | `box-adb device find-text "<query>" [target]` |
| Tap coordinates | `adb shell input tap <x> <y>` | Mouse click | `box-adb device tap <x> <y> [target]` |
| Long-press | `adb shell input swipe x y x y 600` | Mouse hold | `box-adb device long-press <x> <y> [ms] [target]` |
| Swipe | `adb shell input swipe x1 y1 x2 y2 ms` | Mouse drag | `box-adb device swipe <x1> <y1> <x2> <y2> [ms] [target]` |
| Key event | `adb shell input keyevent <code>` | Keyboard | `box-adb device key <keycode> [target]` |
| Type UTF-8 / Vietnamese / Emoji | `adb shell input text ...` (ASCII only) | Paste via clipboard | `box-adb device type "Xin chào 👋" [--clear] [--no-paste] [target]` |
| Read / write clipboard | ❌ | Host sync only | `box-adb device clipboard get [target]`<br>`box-adb device clipboard set "text" [--paste] [target]` |

### C. Screen & Mirroring

| Task | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| Screenshot (fast JPEG; Quick Bar **Shot** saves PNG) | `adb exec-out screencap -p > out.png` (~1,005 ms) | ❌ | `box-adb device screenshot [path] [max_size] [target]` (~19 ms JPEG) |
| Display power (`on` / `off` / `wake`) | `adb shell input keyevent 223/224` | `scrcpy -S` (screen off) | `box-adb device screen <on\|off\|wake> [target]` |
| Live screen mirror (macOS) | ❌ | `scrcpy -s <ser>` | `box-adb mirror` or `box-adb mirror pixel5` (`-s <target>`) |
| Mirror with screen off + stay awake | ❌ | `scrcpy -Sw` | `box-adb mirror -Sw [target]` (or `--screen-off --stay-awake`) |
| Mirror max size / no audio | ❌ | `scrcpy -m 1280 --no-audio` | `box-adb mirror -m 1280 --no-audio` |
| Record H.264 stream / gaming keymap | ❌ | `scrcpy -r out.mp4` | `box-adb mirror -r out.h264 --keymap game.cfg` |

### D. Apps, Shell & Logs

| Task | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| List 3rd-party apps | `adb shell pm list packages -3` | — | `box-adb device apps [filter] [target]` |
| Launch app | `adb shell monkey -p <pkg> ...` | `scrcpy --start-app=<pkg>` | `box-adb device launch <pkg> [target]` |
| Force-stop app | `adb shell am force-stop <pkg>` | — | `box-adb device force-stop <pkg> [target]` (or `stop`) |
| Install / uninstall APK | `adb install -r app.apk`<br>`adb uninstall <pkg>` | Drag & drop APK (install only) | `box-adb device install <apk> [target]`<br>`box-adb device uninstall <pkg> --yes [target]` |
| Run shell command | `adb shell "<cmd>"` | ❌ | `box-adb -s pixel5 shell "<cmd>"` or `box-adb device -s pixel5 shell "<cmd>"` |
| Recent logcat | `adb logcat -v time -t 50` | ❌ | `box-adb device logcat [filter] [--lines N] [target]` |

### E. Files, Ports & AI Agent

| Task | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| List remote dir | `adb shell ls -la <path>` | ❌ | `box-adb device ls [remote_path] [target]` |
| Pull / Push file | `adb pull <remote> [local]`<br>`adb push <local> <remote>` | Push APK/files via drag & drop | `box-adb device pull <remote> [local] [target]`<br>`box-adb device push <local> <remote> [target]` |
| Forward ports | `adb forward <local> <remote>`<br>`adb forward --list`<br>`adb forward --remove <local>` | Via `adb` | `box-adb device forward <local> <remote> [target]`<br>`box-adb device forward --list` (or `forwards`)<br>`box-adb device forward --remove <local>` (or `kill-forward`) |
| Reverse ports | `adb reverse <remote> <local>`<br>`adb reverse --list`<br>`adb reverse --remove <remote>` | Via `adb` | `box-adb device reverse <remote> <local> [target]`<br>`box-adb device reverse --list` (or `reverses`)<br>`box-adb device reverse --remove <remote>` (or `kill-reverse`) |
| AI Agent MCP Server | ❌ | ❌ | `box-adb mcp` (30 tools over stdio) |

---

## 4. `scrcpy` Shortcut Cheat Sheet for `box-adb mirror` (macOS)

| Action | `scrcpy` | `box-adb mirror` |
| :--- | :--- | :--- |
| Turn device screen off | `Alt+O` | `Option+O` (or Quick Bar **Screen-Off**) |
| Turn device screen on | `Alt+Shift+O` | `Option+Shift+O` |
| Home / Back / App Switch | `Alt+H` / `Alt+B` / `Alt+S`<br>Middle-click / Right-click | `Option+H` / `Option+B` / `Option+S`<br>Middle-click (Home) / Right-click (Back or Wake) |
| Power / Volume Up & Down | `Alt+P` / `Alt+Up` / `Alt+Down` | `Option+P` / `Option+Up` / `Option+Down` |
| Save screenshot | — | Quick Bar **Shot** (`screenshot.png`) |
| Expand / collapse notifications | `Alt+N` / `Alt+Shift+N` | `Option+N` / `Option+Shift+N` |
| Copy / Cut / Paste clipboard | `Cmd+C` / `Cmd+X` / `Cmd+V` | `Cmd+C` / `Cmd+X` / `Cmd+V` (or `Option+V`; synced with macOS clipboard) |
| App shortcuts (Select All, Undo/Redo, Ctrl+C) | `Cmd+A` / `Cmd+Z` / `Cmd+Shift+Z` | `Cmd+A` / `Cmd+Z` / `Cmd+Shift+Z` / `Ctrl+<key>` |
| Close mirror window cleanly | `Cmd+Q` / `Cmd+W` | `Cmd+Q` / `Cmd+W` (restores screen & device settings) |
| Pinch-to-zoom | `Ctrl+Drag` | `Ctrl+Drag` or `Option+Drag` |
| Reload keymap file | — | `Option+R` |
