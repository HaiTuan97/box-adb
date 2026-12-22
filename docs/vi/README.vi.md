# box-adb

**ADB viết lại bằng Rust. Nhanh hơn tới 823 lần.**

> Đúng, benchmark không công bằng. Chờ 2.4 giây để đọc cây UI cũng vậy.

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crate` · `30 công cụ MCP` · `2 thiết bị` · `128 test` · `823× trường hợp tốt nhất`

[English](../../README.md) · **Tiếng Việt** · [简体中文](../zh-CN/README.zh-CN.md) · [繁體中文 (香港)](../zh-HK/README.zh-HK.md) · [日本語](../ja/README.ja.md) · [한국어](../ko/README.ko.md) · [Русский](../ru/README.ru.md) · [Español](../es/README.es.md) · [Português](../pt-BR/README.pt-BR.md) · [Bahasa Indonesia](../id/README.id.md) · [Français](../fr/README.fr.md) · [Deutsch](../de/README.de.md) · [हिन्दी](../hi/README.hi.md) · [العربية](../ar/README.ar.md) · [ไทย](../th/README.th.md) · [Changelog](CHANGELOG.vi.md)

![box-adb — Viết lại ADB bằng Rust. Nhanh hơn tới 823 lần.](../../pr-images/box-adb-pr-1-benchmark_vi.png)

## box-adb là gì?

`box-adb` là ADB client thuần Rust kèm bộ công cụ điều khiển thiết bị Android. Nó nói chuyện với ADB Server đang chạy sẵn trên máy (`127.0.0.1:5037`) — không thay daemon — và có bốn hình thái: thư viện Rust, CLI trên máy host, MCP server cho AI agent, và chiếu màn hình.

ADB được viết lại bằng Rust để giảm độ trễ của CLI. Dự án nhắm tới các đội điều khiển điện thoại Android thật từ Mac: Pixel 5 (`redfin`, Android 14) và Galaxy Z Fold 3 (`q2q`, Android 15).

## Điểm chính

- **Một lõi, ba mặt tiền** — thư viện, CLI và MCP server dùng chung hành vi thay vì mỗi nơi một lệnh riêng.
- **Alias thiết bị** — dùng `pixel5` / `zfold3` thay cho serial dài; serial vẫn hoạt động khi có nhiều máy.
- **UI có cấu trúc** — đọc cây UI, tìm node, rồi tap / swipe / nhấn giữ theo node thay vì đoán toạ độ.
- **Nhập chữ trực tiếp** — tiếng Việt có dấu, emoji và chữ hỗn hợp Anh–Việt vào dưới dạng UTF-8, không bị bàn phím Telex biến dạng.
- **Ảnh chụp nhanh** — 1.51 ms (khung hình sẵn) hoặc 14.97–67.78 ms (chụp trực tiếp) cho khung 720p.
- **File hai chiều** — push, pull và liệt kê thư mục.
- **Quản lý app** — cài, gỡ, mở và dừng app.
- **Phiên ADB gọn gàng** — forward/reverse tự dọn khi phiên kết thúc.
- **Logcat và pair Wi-Fi** ngay trong CLI và MCP server.
- **Chiếu màn hình** kèm điều khiển trong `box-mirror`.
- **Theo dõi thiết bị** — danh sách tự cập nhật khi cắm hoặc rút máy.

## Tính năng đã phát hành

![box-adb — Biến AI thành Trợ lý bấm điện thoại thay bạn (31 kỹ năng)](../../pr-images/box-adb-pr-4-mcp-wide_vi.png)

> **Vì sao chuyển từ `adb` + `scrcpy` sang `box-adb`:** một bộ công cụ Rust giữ phiên nóng thay thế hoàn toàn cảnh chờ khởi động tiến trình, kịch bản tap toạ độ dễ gãy và việc phải ghép nhiều tool rời rạc. Danh sách đầy đủ: [`FEATURES.vi.md`](FEATURES.vi.md) · [`FEATURES.md`](../FEATURES.md).

- **Đọc UI dưới 4 ms & chụp màn hình 1.5 ms** — daemon thường trú + shared memory (`dump-ui`, `find-text`, `tap-text`), tự động fallback sang `uiautomator`/ADB khi máy chưa có agent.
- **Tap theo ngữ nghĩa, không đoán toạ độ** — `tap-text` tìm và chạm chỉ trong một kết nối; `record` / `replay` tự phân giải lại nút UI theo danh tính tổ hợp (`id` + `text`/`desc`) kèm guard `wait` / `expect`, không hỏng flow khi giao diện xê dịch.
- **Gõ tiếng Việt có dấu & emoji chuẩn xác** — bơm thẳng UTF-8 (`tap`, `swipe`, `long-press`, `key`, clipboard), không bị bàn phím Telex làm biến dạng chữ.
- **Thay thế `adb` không cần đổi thói quen** — `init zsh|bash|powershell` zero-fork, alias thiết bị (`pixel5`, `zfold3`), đa thiết bị (`-s`, `-d`, `-e`), pair Wi-Fi, dò USB trực tiếp, `push`/`pull`/`ls`, `install` (`-r -t -d -g -l`), `upgrade-agent`.
- **Tích hợp sẵn `box-mirror`** — truyền hình + âm thanh độ trễ thấp, chuột/bàn phím, clipboard 2 chiều, quay màn hình (`-r`), keymap tuỳ chỉnh (`-S`, `-w`, `-t`, `--max-fps`) trên macOS, Linux và Windows.
- **Sinh ra cho AI agent (30 công cụ MCP)** — server stdio JSON-RPC hỗ trợ đa thiết bị qua `serial` và khoá an toàn chỉ đọc (`BOX_REMOTE_READ_ONLY_SHELL`).

## Benchmark

Đo thực tế qua USB trên **Galaxy Z Fold 3 (Android 15)** và **Pixel 5 (Android 14)** ngày 2026-12-21. Thấp hơn là tốt hơn. Bảng đầy đủ đơn máy và chạy song song 2 máy: [`BENCHMARK.vi.md`](BENCHMARK.vi.md) · [`BENCHMARK.md`](../BENCHMARK.md).

| Thao tác | adb / scrcpy 5.1 | box-adb v0.2.0 | Tăng tốc |
| :--- | ---: | ---: | ---: |
| Chụp màn hình 720p (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| Đọc cây UI (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| Kết nối lại phiên (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| Chạm & gửi phím (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| Song song 2 máy: chụp màn hình | 1,187.30 ms | **10.53 ms** | **112.8×** |
| Song song 2 máy: trọn chuỗi 10 lệnh | 4,179.16 ms | **44.48 ms** | **94.0×** |

**Nhanh hơn tới 823 lần** trên đơn máy, và **94 lần** khi chạy trọn chuỗi 10 lệnh song song trên cả 2 máy (`4.18 s → 44.5 ms`).

Nói cho công bằng: `adb` trả giá khởi động tiến trình ở mỗi lệnh, còn `box-adb` giữ phiên nóng. Đó chính là phần "không công bằng" — và cũng chính là thứ người dùng cảm nhận.

![Góc tranh cãi — Đúng — nhưng người dùng chỉ thấy độ trễ.](../../pr-images/box-adb-pr-2-controversy_vi.png)

## So sánh tính năng

![So sánh tính năng — adb vs scrcpy vs box-adb](../../pr-images/box-adb-pr-3-comparison_vi.png)

| Tính năng | adb | scrcpy | box-adb |
| :--- | :---: | :---: | :---: |
| Chiếu màn hình + chuột/phím | Không | Có | Có (`box-mirror`) |
| Cây UI có cấu trúc | Hạn chế (XML thô) | Không | Có |
| Tìm và tap theo node UI | Không | Không | Có |
| Gửi phím | Có | Có | Có |
| Vuốt / nhấn giữ | Có | Có | Có |
| Gõ chữ Unicode, tiếng Việt có dấu | Hạn chế | Có (clipboard) | Có |
| Chụp màn hình | Có | Không | Có |
| Quản lý app (cài / gỡ / mở / dừng) | Có | Hạn chế (cài APK) | Có |
| Truyền file hai chiều | Có | Hạn chế (kéo thả APK) | Có |
| Forward / Reverse cổng | Có | Qua adb | Có |
| Logcat | Có | Không | Có |
| Pair Wi-Fi | Có | Qua adb | Có |
| Alias thiết bị | Không | Không | Có |
| Điều khiển nhiều thiết bị | Có (serial) | Có (serial) | Có (alias hoặc serial) |
| API cho agent (MCP) | Không | Không | Có |

## Cấu trúc dự án

| Crate | Chức năng |
| :--- | :--- |
| `box-adb` | ADB client qua ADB Server: shell, đồng bộ file, forward/reverse, logcat, pair Wi-Fi, cài app, theo dõi thiết bị, alias |
| `box-device-proto` | Giao thức điều khiển dùng chung giữa host và agent trên máy |
| `box-device-client` | Client phía host cho agent trên máy |
| `box-ui-tree` | Mô hình cây UI, selector và bộ đọc UI dump từ ADB |
| `box-device-agent` | Agent Android chạy trên máy (JNI, cdylib) |
| `box-device-cli` | CLI cho thiết bị, app, file, nhập chữ và kiểm tra UI |
| `box-mirror` | Chiếu màn hình kèm điều khiển, âm thanh và giải mã VideoToolbox trên macOS |
| `box-device-mcp` | MCP server mở 30 công cụ cho AI agent |

## Bắt đầu nhanh

### Cài nhanh một lệnh (macOS, Linux & Windows)

Tự động tải bản phát hành mới nhất, kiểm tra SHA-256, cài `box-adb` + `box-mirror`, cấu hình shell (`PATH`, tăng tốc daemon, alias `adb`/`scrcpy`) và khởi chạy sẵn daemon:

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

<details>
<summary>Tuỳ chọn nâng cao (chọn phiên bản, không ghi đè alias adb/scrcpy, cài từ file offline, gỡ cài đặt)</summary>

```sh
# Chọn phiên bản cụ thể hoặc không thêm alias adb/scrcpy
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --version v0.2.0 --no-aliases

# Cài offline từ file release đã tải sẵn
sh install.sh --from-file ./box-adb-0.2.0-macos-universal.tar.gz

# Gỡ cài đặt sạch sẽ
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --uninstall
```

</details>

### Hoặc giao cho AI Agent tự cài

Copy nguyên đoạn prompt dưới đây dán vào Claude Code, OpenCode, Cursor, Codex hoặc Antigravity:

```text
Hãy tự cài đặt box-adb lên máy tôi và cấu hình luôn MCP server:
1. Kiểm tra hệ điều hành và chạy script cài chính thức:
   - macOS / Linux: curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
   - Windows (PowerShell): irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
2. Kiểm tra lại bằng `box-adb --box-version` và liệt kê thiết bị Android đang cắm (`box-adb devices -l`).
3. Đăng ký `box-adb mcp` (chế độ stdio) vào cấu hình MCP của AI agent tôi đang dùng (nếu chưa có), rồi kiểm tra handshake bằng: echo '{"jsonrpc":"2.0","id":1,"method":"initialize"}' | box-adb mcp
4. Báo lại phiên bản đã cài, danh sách thiết bị đang kết nối (hoặc hướng dẫn bật USB Debugging nếu chưa thấy máy) và xác nhận MCP đã sẵn sàng.
```

### Các lệnh dùng hằng ngày

Sau khi cài đặt (và điện thoại Android đã bật USB debugging):

```sh
# thiết bị và alias
box-adb device devices
box-adb device alias set pixel5 08101FDD4000BP
box-adb device status pixel5

# app và nhập liệu
box-adb device apps
box-adb device launch com.instagram.barcelona pixel5
box-adb device type "Xin chào 👋" pixel5

# file và UI
box-adb device ls /sdcard/Download
box-adb device pull /sdcard/Download/photo.jpg
box-adb device install app.apk
box-adb device dump-ui pixel5
box-adb device find-text "Threads" pixel5
```

### Cài thủ công từ gói phát hành

Tải gói tương ứng với hệ điều hành tại [GitHub Releases](https://github.com/bizbox-asia/box-adb/releases). Mỗi archive chứa `box-adb` (`box-adb.exe` trên Windows) đã nhúng sẵn agent Android ARM64 (kèm `box-mirror` trên macOS). Giải nén cùng các file giấy phép. ADB server do Android SDK Platform Tools cung cấp.

```sh
./box-adb devices -l
./box-adb --box-version
./box-adb device status pixel5
./box-adb mcp
./box-adb mirror --serial pixel5
```

Trên Windows dùng `box-adb.exe`. Chiếu màn hình hỗ trợ cả macOS (VideoToolbox), Windows và Linux (OpenH264 nhúng tĩnh). Lệnh ADB giữ cú pháp, đầu ra và mã thoát của Platform Tools — đồng thời `-s <alias>` và `ANDROID_SERIAL=<alias>` tự động giải mã alias đã lưu. Để chuyển đổi không cần đổi lệnh, thêm `alias adb="box-adb"` và `alias scrcpy="box-adb mirror"` (hoặc tạo symlink `adb`/`scrcpy` trỏ tới `box-adb`). Đặt `BOX_ADB_ADB_PATH` khi binary ADB chính thức nằm ngoài `PATH`. Alias được lưu tại `~/.config/box-adb/devices.conf`.

Khi nâng cấp thiết bị đang chạy agent cũ, đóng cửa sổ chiếu màn hình cũ rồi chạy `box-adb device upgrade-agent SERIAL_HOẶC_ALIAS`. Lệnh bàn giao phiên điều khiển giao diện Android trên đúng thiết bị đã chọn.

## MCP server

MCP server mở **30 công cụ**:

- **Thiết bị** (5): `box_device_list`, `box_device_status`, `box_device_pair`, `box_device_connect`, `box_device_disconnect`
- **UI** (7): `box_ui_snapshot`, `box_ui_find`, `box_ui_tap`, `box_key`, `box_text`, `box_swipe`, `box_long_press`
- **Màn hình** (2): `box_screenshot`, `box_screen`
- **App** (5): `box_device_apps`, `box_device_launch`, `box_device_force_stop`, `box_app_install`, `box_app_uninstall`
- **File** (3): `box_fs_list`, `box_fs_pull`, `box_fs_push`
- **Shell & hệ thống** (5): `box_shell`, `box_shell_ro`, `box_intent`, `box_clipboard`, `box_logcat`
- **Cổng** (3): `box_reverse_list`, `box_reverse_add`, `box_reverse_remove`

```sh
# Chạy MCP server qua stdio
box-adb mcp
```

## Dùng với a2a

[a2a](https://a2a.bizbox.asia) gom mọi máy đang chạy agent thành một mạng lưới. Giữ điện thoại cắm vào máy Mac chạy `box-device-mcp`, đưa máy đó vào mạng, và agent ở bất kỳ node nào khác đều điều khiển được thiết bị qua các công cụ `box_*`.

```sh
curl -fsSL https://a2a.bizbox.asia/install.sh | sh
a2a init --name pixel5-mac --mode opencode --workspace .
a2a setup-mcp --target opencode
a2a serve --name pixel5-mac
```

Từ máy khác:

```sh
a2a send pixel5-mac "chụp cây UI rồi tap nút Like"
```

Tài liệu: [a2a.bizbox.asia](https://a2a.bizbox.asia)

## Tài liệu

- [`FEATURES.vi.md`](FEATURES.vi.md) — bảng tính năng & trạng thái ([English](../FEATURES.md))
- [`CHANGELOG.vi.md`](CHANGELOG.vi.md) — nhật ký thay đổi các phiên bản ([English](../CHANGELOG.md))
- [`CLI_MATRIX.vi.md`](CLI_MATRIX.vi.md) — bảng lệnh `adb` | `scrcpy` | `box-adb`, hỗ trợ OS & hướng dẫn chuyển đổi ([English](../CLI_MATRIX.md))
- [`BENCHMARK.vi.md`](BENCHMARK.vi.md) — số đo benchmark song ngữ ([English](../BENCHMARK.md))

## Giấy phép

Bản thân `box-adb` thuộc bản quyền © Bizbox.asia.

Bản phát hành dùng Android SDK Platform Tools trên máy host. Thông tin giấy phép AOSP ADB và libusb áp dụng cho bản Platform Tools được cài riêng. Xem [NOTICE](../../NOTICE) để biết ghi công các thành phần.
