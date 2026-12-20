# box-adb

**ADB viết lại bằng Rust. Nhanh hơn tới 483 lần.**

> Đúng, benchmark không công bằng. Chờ 3 giây để dump UI cũng vậy.

`Rust · edition 2024` · `macOS + Android` · `8 crate` · `30 công cụ MCP` · `2 thiết bị` · `56 test` · `483× trường hợp tốt nhất`

[English](README.md) · [Tiếng Việt](README.vi.md)

![box-adb — Viết lại ADB bằng Rust. Nhanh hơn tới 483 lần.](pr-images/box-adb-pr-1-benchmark_vi.png)

## box-adb là gì?

`box-adb` là ADB client thuần Rust kèm bộ công cụ điều khiển thiết bị Android. Nó nói chuyện với ADB Server đang chạy sẵn trên máy (`127.0.0.1:5037`) — không thay daemon — và có bốn hình thái: thư viện Rust, CLI trên máy host, MCP server cho AI agent, và gương màn hình.

ADB được viết lại bằng Rust để giảm độ trễ của CLI. Dự án nhắm tới các đội điều khiển điện thoại Android thật từ Mac: Pixel 5 (`redfin`, Android 14) và Galaxy Z Fold 3 (`q2q`, Android 15).

## Điểm chính

- **Một lõi, ba mặt tiền** — thư viện, CLI và MCP server dùng chung hành vi thay vì mỗi nơi một lệnh riêng.
- **Alias thiết bị** — dùng `pixel5` / `zfold3` thay cho serial dài; serial vẫn hoạt động khi có nhiều máy.
- **UI có cấu trúc** — đọc cây UI, tìm node, rồi tap / swipe / nhấn giữ theo node thay vì đoán toạ độ.
- **Nhập chữ trực tiếp** — tiếng Việt có dấu, emoji và chữ hỗn hợp Anh–Việt vào dưới dạng UTF-8, không bị bàn phím Telex biến dạng.
- **Ảnh chụp nhanh** — 19.07 ms cho một khung 720p.
- **File hai chiều** — push, pull và liệt kê thư mục.
- **Quản lý app** — cài, gỡ, mở và dừng app.
- **Phiên ADB gọn gàng** — forward/reverse tự dọn khi phiên kết thúc.
- **Logcat và pair Wi-Fi** ngay trong CLI và MCP server.
- **Gương màn hình** kèm điều khiển trong `box-mirror`.
- **Theo dõi thiết bị** — danh sách tự cập nhật khi cắm hoặc rút máy.

## Benchmark

Đo trên Pixel 5 qua USB ngày 2026-12-20. Thấp hơn là tốt hơn. Hệ số = mốc so sánh ÷ box-adb; mốc là `adb`, hoặc `scrcpy` với thao tác kết nối lại phiên.

| Task | adb | scrcpy | box-adb | Speedup |
| :--- | ---: | ---: | ---: | ---: |
| UI tree snapshot | 3,035.4 ms | — | 9.14 ms | 332.1× |
| Screenshot | 1,004.8 ms | — | 19.07 ms | 52.7× |
| Shell `getprop` | 370.7 ms | — | 8.79 ms | 42.2× |
| Shell `uname -m` | 370.7 ms | — | 16.69 ms | 22.2× |
| Key event | 417.2 ms | — | 13.21 ms | 31.6× |
| Session reconnect | — | 4,170.9 ms | 8.63 ms | 483.3× |

**Nhanh hơn tới 483 lần.** Sáu thao tác nằm trong khoảng 22.2 đến 483.3 lần.

Nói cho công bằng: `adb` trả giá khởi động tiến trình ở mỗi lệnh, còn `box-adb` giữ phiên nóng. Đó chính là phần "không công bằng" — và cũng chính là thứ người dùng cảm nhận. Con số 483 lần là kết nối lại phiên so với lúc `scrcpy` khởi động nguội; các thao tác còn lại nằm trong khoảng 22.2 đến 332.1 lần.

![Góc tranh cãi — Đúng một phần. Và bạn vẫn sẽ chọn 9 ms.](pr-images/box-adb-pr-2-controversy_vi.png)

## So sánh tính năng

![So sánh tính năng — adb vs scrcpy vs box-adb](pr-images/box-adb-pr-3-comparison_vi.png)

| Tính năng | adb | scrcpy | box-adb |
| :--- | :---: | :---: | :---: |
| Gương màn hình + chuột/phím | Không | Có | Có (`box-mirror`) |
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
| `box-mirror` | Gương màn hình kèm điều khiển, âm thanh và giải mã VideoToolbox trên macOS |
| `box-device-mcp` | MCP server mở 30 công cụ cho AI agent |

## Bắt đầu nhanh

Yêu cầu: Rust mới (workspace dùng edition 2024), ADB Server đang chạy, và điện thoại Android đã bật USB debugging.

```sh
git clone git@github.com:bizbox-asia/box-adb.git
cd box-adb
cargo build --release --locked
```

Các lệnh dùng hằng ngày:

```sh
# thiết bị và alias
./target/release/box-device-cli devices
./target/release/box-device-cli alias set pixel5 08101FDD4000BP
./target/release/box-device-cli status pixel5

# app và nhập liệu
./target/release/box-device-cli apps
./target/release/box-device-cli launch com.instagram.barcelona pixel5
./target/release/box-device-cli type "Xin chào 👋" pixel5

# file và UI
./target/release/box-device-cli ls /sdcard/Download
./target/release/box-device-cli pull /sdcard/Download/photo.jpg
./target/release/box-device-cli install app.apk
./target/release/box-device-cli dump-ui pixel5
./target/release/box-device-cli find-text "Threads" pixel5
```

### Từ bản đóng gói phát hành

Bản phát hành chỉ gồm binary và tài liệu — không kèm source code:

| Thư mục | Nội dung |
| :--- | :--- |
| `macos-universal/bin/` | `box-device-cli`, `box-device-mcp`, `box-mirror` |
| `linux-x86_64/bin/` | `box-device-cli`, `box-device-mcp` |
| `windows-x86_64/bin/` | `box-device-cli.exe`, `box-device-mcp.exe` |
| `android/` | `libbox_device_agent.so`, `classes.dex` |

Đưa binary host vào `PATH`, chép các file Android vào `~/.config/box-remote/`, rồi đăng ký `box-device-mcp` với MCP host của bạn.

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
cargo build -p box-device-mcp --release
./install-opencode-mcp.sh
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

## Kiểm thử

```sh
cargo test --workspace --locked
```

**56 qua, 0 hỏng, 14 bỏ qua** — các test bỏ qua cần thiết bị thật.
