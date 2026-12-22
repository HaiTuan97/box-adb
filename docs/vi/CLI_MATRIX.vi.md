# Bảng đối chiếu lệnh & Hướng dẫn chuyển đổi `box-adb` v0.2.0 (`adb` / `scrcpy` → `box-adb`)

[English](../CLI_MATRIX.md) · [Tiếng Việt](CLI_MATRIX.vi.md)

Bảng tra cứu nhanh để chuyển từ **`adb`** và **`scrcpy`** sang **`box-adb v0.2.0`** trên **macOS**, **Linux** và **Windows**.

---

## 1. Ma trận hỗ trợ theo hệ điều hành

| Khả năng | Lệnh | macOS (`universal`) | Linux (`x86_64`) | Windows (`x86_64`) | Ghi chú |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **Chạy thẳng lệnh `adb` (Platform Tools)** | `box-adb <adb-args>` | ✅ | ✅ | ✅ | Dùng `adb` trong `PATH` hoặc `BOX_ADB_ADB_PATH`; tự giải mã `-s <alias>` & `-H`/`-P`/`-L` |
| **CLI điều khiển thiết bị nhanh** | `box-adb device <cmd>` | ✅ | ✅ | ✅ | CLI gọn nhẹ `2.7 MB`, đã nhúng sẵn agent Android ARM64 |
| **Daemon nền trên máy host** | `box-adb daemon [start\|stop\|status]` | ✅ | ✅ | ✅ | Giữ phiên nóng cho từng máy & danh sách thiết bị sống trong RAM |
| **Tích hợp shell tăng tốc** | `box-adb init <zsh\|bash\|powershell>` | ✅ | ✅ | ✅ | Chuyển thẳng lệnh `box-adb` tới daemon nền (~1–12 ms) |
| **Tìm thiết bị USB trực tiếp** | `box-adb device --direct-usb devices` | ✅ | ✅ | ✅ | Liệt kê điện thoại Android qua USB mà không cần ADB server |
| **MCP Server (30 công cụ AI)** | `box-adb mcp` | ✅ | ✅ | ✅ | JSON-RPC qua stdio (hỗ trợ `--help`); đa thiết bị qua `serial` |
| **Tên ngắn (Alias) thiết bị** | `box-adb device alias ...` | ✅ | ✅ | ✅ | Lưu tại `~/.config/box-adb/devices.conf` (`%USERPROFILE%` trên Windows) |
| **Chiếu màn hình + âm thanh đa OS** | `box-adb mirror [opts]` | ✅ | ✅ | ✅ | Gọi `box-mirror` đi kèm (`BOX_ADB_MIRROR_PATH`), không cần FFmpeg ngoài |
| **Trợ giúp, phiên bản & thông tin agent** | `box-adb --box-help`, `--box-version`, `agent-info` | ✅ | ✅ | ✅ | Chạy được ngay cả khi máy chưa cài Platform Tools `adb` |

---

## 2. Chuyển đổi trong 5 giây (dành cho người dùng `adb` & `scrcpy`)

**Nguyên tắc nhanh:**
- **Giữ nguyên thói quen `adb`:** `box-adb <mọi-lệnh-adb>` giữ đúng cú pháp của Platform Tools `adb`, đồng thời `box-adb -s <alias>` tự đổi tên ngắn đã lưu trong `devices.conf`.
- **Dùng `box-adb device [-s <target>] <cmd>` để tự động hoá siêu nhanh:** chạm/gửi phím ~`1.2 ms`, đọc cây UI `3.8–12.6 ms` (`dump-ui`, `find-text`), gõ tiếng Việt UTF-8 (`type`), chụp màn hình 720p `1.5 ms` khung sẵn (`15–68 ms` chụp trực tiếp), `clipboard` và chạy song song nhiều máy (`44.5 ms` cho trọn chuỗi 10 lệnh trên 2 máy).
- **Dùng `box-adb mirror` trên macOS, Linux và Windows để thay `scrcpy`** (`-s`, `-d`, `-e`, `-S`, `-w`, `-t`, `-Sw`, `-m`, `--max-fps`, `--always-on-top`, `--window-title`, `--no-audio`, `--no-audio-playback`, `-r`, `--keymap`).

- **macOS / Linux (`zsh` / `bash`):**
  ```sh
  # Giữ nguyên lệnh adb & scrcpy + tăng tốc qua daemon (~1–12 ms):
  alias adb="box-adb"
  alias scrcpy="box-adb mirror"
  eval "$(box-adb init zsh)"     # hoặc `eval "$(box-adb init bash)"`

  # Tuỳ chọn: tạo symlink `adb` và `scrcpy` cho script/CI không tương tác
  # (tự bỏ qua chính mình trên PATH — chỉ cần BOX_ADB_ADB_PATH nếu adb gốc nằm ngoài PATH):
  ln -sf /path/to/box-adb ~/bin/adb
  ln -sf /path/to/box-adb ~/bin/scrcpy
  ```
- **Windows (PowerShell):**
  ```powershell
  # Giữ nguyên lệnh adb & scrcpy + tăng tốc trên PowerShell:
  Set-Alias adb box-adb.exe
  function scrcpy { box-adb.exe mirror @args }
  box-adb.exe init powershell | Invoke-Expression
  ```
- **Gọi đa chế độ & binary đi kèm:** `box-adb` giữ dung lượng gọn nhẹ (`2.7 MB`) và tự gọi `box-mirror` (`box-mirror.exe` trên Windows) khi dùng chế độ `mirror`/`scrcpy`. Khi symlink hoặc đổi tên `box-adb` thành `scrcpy`, `box-mirror`, `box-device-cli` hay `box-device-mcp`, công cụ sẽ tự chọn đúng chế độ tương ứng.

---

## 3. Bảng đối chiếu lệnh: `adb` | `scrcpy` | `box-adb`

> Thay `[target]` bằng **serial** (`08101FDD4000BP`) hoặc **alias** (`pixel5`, `zfold3`) đặt ở cuối lệnh hoặc qua `-s <target>` / `--serial=<target>` (`box-adb -s pixel5 device apps`). Nên dùng `-s <target>` khi cắm nhiều máy hoặc khi bỏ qua các tham số tuỳ chọn ở giữa (`apps`, `ls`, `pull`, `screenshot`). Chạy `box-adb device <cmd> --help` để xem đầy đủ cờ của từng lệnh.

### A. Thiết bị, Alias, Daemon & Kết nối Wi-Fi

| Tác vụ | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| Liệt kê thiết bị | `adb devices -l` | — | `box-adb devices -l`, `box-adb device devices` (~1.4 ms), hoặc `box-adb device --direct-usb devices` (không cần ADB server) |
| Đặt / xoá / xem alias | ❌ (tự đặt biến môi trường) | ❌ | `box-adb device alias set pixel5 08101FDD4000BP`<br>`box-adb device alias remove pixel5`<br>`box-adb device alias list` |
| Quản lý host daemon | `adb start-server` / `kill-server` | — | `box-adb daemon start\|stop\|status` |
| Bật shell hook tăng tốc | ❌ | ❌ | `eval "$(box-adb init zsh)"` / `bash` / `powershell` |
| Trỏ tới ADB server riêng | `adb -H <host> -P <port> ...` | Qua `ADB_SERVER_SOCKET` | `box-adb -H <host> -P <port> ...` hoặc `-L <socket>` |
| Xem thông tin máy & IP Wi-Fi | `adb -s <ser> shell getprop ...` | — | `box-adb -s <target> device status` |
| Ghép đôi Wi-Fi (Android 11+) | `adb pair <ip:port> <code>` | — | `box-adb device pair <ip:port> <code>` |
| Kết nối / ngắt Wi-Fi | `adb connect <ip:port>` | `scrcpy --tcpip` | `box-adb device connect <ip:port>`<br>`box-adb device disconnect <ip:port>` |
| Chuyển chế độ không dây | `adb tcpip [port]` / `adb usb` | `scrcpy --tcpip` | `box-adb tcpip [port]`<br>`box-adb usb` (chạy native khi có ADB server TCP đang hoạt động, dùng Platform Tools để khởi động ADB server cục bộ hoặc kết nối qua socket Unix) |
| Xem build ID / nâng cấp agent | ❌ | ❌ | `box-adb agent-info`<br>`box-adb device upgrade-agent <target>` |

### B. Đọc UI & Điều khiển nhập liệu

| Tác vụ | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| Đọc cây UI có cấu trúc | `adb shell uiautomator dump && cat ...` (2,185–2,418 ms) | ❌ | `box-adb -s <target> device dump-ui` (3.8–12.6 ms) |
| Tìm nút UI theo chữ / mô tả | ❌ (tự grep XML) | ❌ | `box-adb -s <target> device find-text "<query>"` |
| Chạm theo toạ độ | `adb shell input tap <x> <y>` (97–173 ms) | Click chuột | `box-adb -s <target> device tap <x> <y>` (~1.2 ms) |
| Nhấn giữ | `adb shell input swipe x y x y 600` | Giữ chuột | `box-adb -s <target> device long-press <x> <y> [ms]` |
| Vuốt màn hình | `adb shell input swipe x1 y1 x2 y2 ms` | Kéo chuột | `box-adb -s <target> device swipe <x1> <y1> <x2> <y2> [ms]` |
| Gửi phím điều khiển | `adb shell input keyevent <code>` (105–172 ms) | Bàn phím | `box-adb -s <target> device key <keycode>` (~1.2 ms) |
| Gõ tiếng Việt UTF-8 / Emoji | `adb shell input text ...` (chỉ ASCII) | Dán qua clipboard | `box-adb -s <target> device type "Xin chào 👋" [--clear] [--no-paste]` |
| Đọc / ghi clipboard | ❌ | Chỉ đồng bộ máy host | `box-adb -s <target> device clipboard get`<br>`box-adb -s <target> device clipboard set "text" [--paste]` |

### C. Màn hình & Chiếu màn hình đa nền tảng

| Tác vụ | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| Chụp màn hình (JPEG 720p nhanh; nút **Shot** lưu PNG) | `adb exec-out screencap -p > out.png` (546–1,243 ms) | ❌ | `box-adb -s <target> device screenshot [path] [max_size]` (1.5 ms khung sẵn / 15–68 ms trực tiếp) |
| Bật / tắt / đánh thức màn hình | `adb shell input keyevent 223/224` | `scrcpy -S` (tắt màn hình) | `box-adb -s <target> device screen <on\|off\|wake>` |
| Chiếu màn hình trực tiếp (macOS / Linux / Windows) | ❌ | `scrcpy -s <ser>` | `box-adb mirror` hoặc `box-adb mirror -s pixel5` |
| Chọn nhanh 1 máy USB / TCP | `adb -d` / `adb -e` | `scrcpy -d` / `scrcpy -e` | `box-adb mirror -d` / `box-adb mirror -e` |
| Chiếu tắt màn + giữ sáng + hiện điểm chạm | ❌ | `scrcpy -Sw -t` | `box-adb mirror -Sw -t [target]` (`--screen-off --stay-awake --show-touches`) |
| Chỉnh kích thước, FPS, tiêu đề, luôn nổi | ❌ | `scrcpy -m 1280 --max-fps 60 --always-on-top` | `box-adb mirror -m 1280 --max-fps 60 --always-on-top --window-title "Pixel 5"` |
| Tuỳ chỉnh âm thanh khi chiếu | ❌ | `scrcpy --no-audio` / `--no-audio-playback` | `box-adb mirror --no-audio` / `--no-audio-playback` |
| Ghi luồng H.264 / keymap chơi game | ❌ | `scrcpy -r out.mp4` | `box-adb mirror -r out.h264 --keymap game.cfg` |

### D. Ứng dụng, Shell & Log

| Tác vụ | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| Liệt kê app bên thứ ba | `adb shell pm list packages -3` | — | `box-adb -s <target> device apps [filter]` |
| Mở ứng dụng | `adb shell monkey -p <pkg> ...` | `scrcpy --start-app=<pkg>` | `box-adb -s <target> device launch <pkg>` |
| Dừng hẳn ứng dụng | `adb shell am force-stop <pkg>` | — | `box-adb -s <target> device force-stop <pkg>` (hoặc `stop`) |
| Cài APK (kèm cờ) | `adb install -r -d -g app.apk` | Kéo thả APK | `box-adb -s <target> device install [-r\|-t\|-d\|-g\|-l] <apk>` |
| Gỡ ứng dụng | `adb uninstall [-k] <pkg>` | ❌ | `box-adb -s <target> device uninstall [-k] <pkg> --yes` |
| Chạy lệnh shell | `adb shell "<cmd>"` | ❌ | `box-adb -s pixel5 shell "<cmd>"` hoặc `box-adb -s pixel5 device shell "<cmd>"` |
| Xem logcat gần nhất | `adb logcat -d -t 50` | ❌ | `box-adb -s <target> device logcat [filter] [-d] [-t N\|--lines N]` |

### E. File, Cổng kết nối, Đa thiết bị & AI Agent

| Tác vụ | `adb` | `scrcpy` | `box-adb` |
| :--- | :--- | :--- | :--- |
| Liệt kê thư mục trên máy | `adb shell ls -la <path>` | ❌ | `box-adb -s <target> device ls [remote_path]` |
| Tải về / Đẩy file lên máy | `adb pull <remote> [local]`<br>`adb push <local> <remote>` | Kéo thả APK/file | `box-adb -s <target> device pull <remote> [local]`<br>`box-adb -s <target> device push <local> <remote>` |
| Forward cổng | `adb forward [--no-rebind] <local> <remote>`<br>`adb forward --list`<br>`adb forward --remove <local>` / `--remove-all` | Qua `adb` | `box-adb -s <target> device forward [--no-rebind] <local> <remote>`<br>`box-adb -s <target> device forward --list` (hoặc `forwards`)<br>`box-adb -s <target> device forward --remove <local>` / `--remove-all` (hoặc `kill-forward`) |
| Reverse cổng | `adb reverse [--no-rebind] <remote> <local>`<br>`adb reverse --list`<br>`adb reverse --remove <remote>` / `--remove-all` | Qua `adb` | `box-adb -s <target> device reverse [--no-rebind] <remote> <local>`<br>`box-adb -s <target> device reverse --list` (hoặc `reverses`)<br>`box-adb -s <target> device reverse --remove <remote>` / `--remove-all` (hoặc `kill-reverse`) |
| Chạy song song 2+ điện thoại | Mở nhiều tiến trình `adb -s <ser>` (4.18 s / 10 lệnh) | Mở nhiều cửa sổ rời | Chạy đồng thời `box-adb -s pixel5 ...` & `box-adb -s zfold3 ...` qua daemon (44.5 ms / 10 lệnh) |
| MCP Server cho AI Agent | ❌ | ❌ | `box-adb mcp` (30 công cụ qua stdio, hỗ trợ chọn nhiều máy theo `serial`) |

---

## 4. Bảng phím tắt `scrcpy` trên `box-adb mirror` (macOS / Linux / Windows)

> Trên **macOS**, dùng phím **`Option`** và **`Cmd`**. Trên **Linux & Windows**, dùng **`Alt`** và **`Ctrl`** (kèm **`Alt+F4`** để đóng gọn cửa sổ).

| Thao tác | `scrcpy` | `box-adb mirror` |
| :--- | :--- | :--- |
| Tắt màn hình điện thoại | `Alt+O` | `Option+O` (macOS) / `Alt+O` (Linux/Win) hoặc nút **Screen-Off** trên Quick Bar |
| Bật lại màn hình điện thoại | `Alt+Shift+O` | `Option+Shift+O` / `Alt+Shift+O` |
| Home / Back / Đa nhiệm | `Alt+H` / `Alt+B` / `Alt+S`<br>Chuột giữa / Chuột phải | `Option/Alt + H / B / S`<br>Chuột giữa (Home) · Chuột phải (Back hoặc đánh thức) |
| Nút Nguồn / Tăng & Giảm âm lượng | `Alt+P` / `Alt+Up` / `Alt+Down` | `Option/Alt + P / Up / Down` |
| Lưu ảnh chụp màn hình | — | Nút **Shot** trên Quick Bar (`screenshot.png`) |
| Mở / đóng thanh thông báo | `Alt+N` / `Alt+Shift+N` | `Option/Alt + N` / `Shift+N` |
| Sao chép / Cắt / Dán clipboard | `Cmd/Ctrl + C / X / V` | `Cmd/Ctrl + C / X / V` (hoặc `Option+V` trên macOS; tự đồng bộ clipboard máy host) |
| Phím tắt trong app (Chọn tất cả, Hoàn tác/Làm lại) | `Cmd/Ctrl + A / Z / Shift+Z` | `Cmd/Ctrl + A / Z / Shift+Z` |
| Đóng cửa sổ chiếu màn hình gọn gàng | `Cmd+Q` / `Cmd+W` / `Alt+F4` | `Cmd+Q` / `Cmd+W` (macOS) · `Alt+F4` (Linux/Win) — tự khôi phục màn hình & cài đặt |
| Phóng to / thu nhỏ (Pinch-to-zoom) | `Ctrl+Drag` | `Ctrl+Drag` hoặc `Option/Alt+Drag` |
| Tải lại file keymap | — | `Option+R` / `Alt+R` |
