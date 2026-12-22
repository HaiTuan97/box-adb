# Tính năng & Trạng thái

[English](../FEATURES.md) · [Tiếng Việt](FEATURES.vi.md)

Checklist sống về những gì `box-adb` đã có và những gì đang dự kiến trong bản mở.

Nguồn cho phần hệ sinh thái: [adb manual](https://android.googlesource.com/platform/packages/modules/adb/+/refs/heads/main/docs/user/adb.1.md)
và [tài liệu scrcpy / bản v5.1](https://github.com/Genymobile/scrcpy).

## Chú giải

| Ký hiệu | Ý nghĩa |
| :---: | :--- |
| ✅ | Đã có |
| ⬜ | Chưa có |
| 🚫 | Đã cân nhắc và chưa khuyến nghị |

## Tổng quan trạng thái

| Nhóm | ✅ | ⬜ | 🚫 |
| :--- | ---: | ---: | ---: |
| Thiết bị & kết nối | 7 | 3 | 0 |
| Tự động hoá UI | 9 | 1 | 0 |
| Ghi & phát lại | 6 | 0 | 0 |
| MCP / agent | 4 | 1 | 0 |
| Chiếu màn hình | 10 | 11 | 0 |
| File & ứng dụng | 5 | 1 | 1 |
| Build, tài liệu & test | 7 | 0 | 0 |

---

## 1. Thiết bị & kết nối

- [x] ✅ ADB client thuần Rust qua ADB server cục bộ
- [x] ✅ Chọn thiết bị khi có nhiều máy (`-s`, `--serial=`, `ANDROID_SERIAL`, `-d`, `-e`)
- [x] ✅ Alias thiết bị dễ nhớ trong `~/.config/box-adb/devices.conf`
- [x] ✅ Pair / connect / disconnect không dây
- [x] ✅ Dò USB trực tiếp không cần ADB server
- [x] ✅ Daemon thường trú + tích hợp shell zero-fork (`init zsh|bash|powershell`)
- [x] ✅ `tcpip` / `usb` toggle (chuyển thiết bị USB sang TCP và ngược lại)
- [ ] ⬜ `mdns services` discovery
- [ ] ⬜ `wait-for-*` theo state/transport
- [ ] ⬜ `get-state` / `get-serialno` / `get-devpath`

## 2. Tự động hoá UI

- [x] ✅ `dump-ui` (kèm `--refresh`)
- [x] ✅ `find-text` tìm trực tiếp trên máy
- [x] ✅ `tap-text` (tìm + tap trong một kết nối)
- [x] ✅ `tap` / `swipe` / `long-press` / `key`
- [x] ✅ Đọc/ghi clipboard
- [x] ✅ Bật/tắt/đánh thức màn hình
- [x] ✅ Chụp màn hình nhanh (agent + shared memory)
- [x] ✅ Đường dự phòng chậm (uiautomator / ADB shell) khi agent không khả dụng
- [x] ✅ Snapshot / find / tap-theo-selector có cấu trúc trong MCP
- [ ] ⬜ Retry có kiểm tra lại điều kiện, scroll-to-find, rẽ nhánh

## 3. Ghi & phát lại

- [x] ✅ `record start|stop|status|show|clear`
- [x] ✅ `replay` với phân giải lại target theo ngữ nghĩa
- [x] ✅ Guard `wait` / `expect` + số liệu replay
- [x] ✅ Danh tính target tổ hợp (id + text/desc)
- [x] ✅ Giữ nguyên text UTF-8 trong bản ghi
- [x] ✅ File ghi 0600 (file mới chỉ chủ sở hữu đọc được; `record start` cũng sửa file đã có)

## 4. MCP / agent

- [x] ✅ MCP server stdio JSON-RPC
- [x] ✅ Nhiều thiết bị qua `serial`
- [x] ✅ Chế độ chỉ đọc (`BOX_REMOTE_READ_ONLY_SHELL` bỏ `box_shell` và `box_reverse_add`)
- [x] ✅ Tool shell / UI / input / apps / files / logs / wireless
- [ ] ⬜ Thêm tool cấp ứng dụng (`facebook_create_post`, `youtube_upload`, …)

## 5. Chiếu màn hình (`box-mirror`)

- [x] ✅ Truyền video + audio
- [x] ✅ Input bàn phím / chuột
- [x] ✅ Ghi lại (`-r`)
- [x] ✅ `-m` / `--max-fps` / `--always-on-top` / `--window-title`
- [x] ✅ `--no-audio` / `--no-audio-playback` (hiện cả hai đều tắt thu audio)
- [x] ✅ `-S` tắt màn hình / `-w` giữ thức / `-t` hiện điểm chạm
- [x] ✅ Keymap tuỳ chỉnh
- [x] ✅ Clipboard hai chiều (cơ bản)
- [x] ✅ Build cho Windows / macOS / Linux
- [x] ✅ Chọn serial (`-s`, positional) cùng `-d` / `-e`
- [ ] ⬜ Chế độ OTG và input UHID (`--otg`, `--keyboard=uhid`, `--mouse=uhid`, `--gamepad`)
- [ ] ⬜ Màn hình ảo / phụ (`--new-display`, `--display-id`, `--list-displays`)
- [ ] ⬜ Chiếu camera (`--video-source=camera`, `--camera-facing`, `--camera-size`)
- [ ] ⬜ Nguồn audio (`--audio-source=mic`, `--no-video`, chỉ audio)
- [ ] ⬜ `--start-app`
- [ ] ⬜ Tuỳ chọn vòng đời (`--pause-on-exit`, `--power-off-on-close`, `--no-cleanup`, `--keep-active`)
- [ ] ⬜ Tuỳ chọn clipboard autosync (`--clipboard-autosync`, `--no-clipboard-autosync`, `--legacy-paste`)
- [ ] ⬜ `--print-fps`
- [ ] ⬜ Headless / `--no-window`
- [ ] ⬜ V4L2 webcam sink (Linux)
- [ ] ⬜ USB trực tiếp cho mirror (hiện đi qua ADB server)

## 6. File & ứng dụng

- [x] ✅ `push` / `pull` / `ls`
- [x] ✅ `install` / `uninstall`
- [x] ✅ `launch` / `force-stop`
- [x] ✅ `upgrade-agent`
- [x] ✅ Tuỳ chọn cài APK (`-r -t -d -g -l`)
- [ ] ⬜ `install-multiple` / `install-multi-package`
- [ ] 🚫 `backup` / `restore` (Android đã bỏ khuyến nghị)

## 7. Build, tài liệu & test

- [x] ✅ Rust workspace 8 crate
- [x] ✅ Script release đa nền tảng
- [x] ✅ Tài liệu song ngữ (EN / VI) cùng 14 ngôn ngữ README public
- [x] ✅ Changelog 6 ngôn ngữ
- [x] ✅ Bảng đối chiếu lệnh (CLI matrix)
- [x] ✅ Benchmark (Rust benches + số liệu đã đo)
- [x] ✅ Bộ test unit + integration Rust

---

## Top 10 từ cộng đồng adb / scrcpy nên cân nhắc

Xếp theo giá trị với dự án này, không theo độ phổ biến upstream. Ưu tiên:
**P1** = làm tiếp, **P2** = sau learning loop, **P3** = nice to have.

| # | Tính năng | Nguồn | Vì sao quan trọng | Trạng thái | Ưu tiên | Effort | Rủi ro |
| ---: | :--- | :---: | :--- | :---: | :---: | :---: | :---: |
| 1 | `wait-for-*` (device/recovery/usb/local/any) + `get-state`/`get-serialno`/`get-devpath` | adb | Nền tảng cho scripting/CI; kết hợp tự nhiên với `--direct-usb` và cache thiết bị của daemon | ⬜ | **P1** | S | Thấp |
| 2 | `tcpip <port>` / `usb` toggle + `mdns services` | adb | Wireless đã xong một nửa (pair/connect); cần thêm discovery và chuyển ngược lại | ⬜ | **P1** | S | Thấp |
| 3 | `exec-out` + cờ pty cho shell (`-t`, `-T`, `-n`) | adb | Output an toàn cho dữ liệu nhị phân, tránh PTY chèn newline; hữu ích cho screenshot/tar/forensics | ⬜ | **P1** | S–M | Thấp |
| 4 | `reboot [bootloader\|recovery\|sideload]` + wait-for-reboot | adb | Tự động hoá vòng đời thiết bị; cần cho nâng cấp agent/CI | ⬜ | **P2** | S | Trung bình |
| 5 | `--otg` + input UHID (`--keyboard=uhid`, `--mouse=uhid`, `--gamepad`) | scrcpy | Điều khiển không cần adb/debugging; dùng được trên máy bị khoá | ⬜ | **P2** | M | Thấp |
| 6 | Màn hình ảo / phụ (`--new-display`, `--display-id`, `--list-displays`) | scrcpy | Rất hợp cho Fold/tablet và tự động hoá headless | ⬜ | **P2** | M | Trung bình |
| 7 | Chiếu camera (`--video-source=camera`, `--camera-facing`, `--camera-size`) | scrcpy | Thu nội dung cho creator; tái dùng pipeline GetFrame | ⬜ | **P2** | M | Thấp |
| 8 | Nguồn audio (`--audio-source=mic`, `--no-video`) | scrcpy | Thu giọng nói và phiên chỉ audio | ⬜ | **P3** | M | Thấp |
| 9 | `--start-app` + vòng đời (`--pause-on-exit`, `--power-off-on-close`, `--no-cleanup`, `--keep-active`) | scrcpy | Làm phiên mirror tất định khi chạy script | ⬜ | **P3** | S | Thấp |
| 10 | Headless / streaming: `--no-window`, `--print-fps`, `--v4l2-sink` (Linux), tuỳ chọn codec/bitrate | scrcpy | Ghi hình và dùng webcam không cần GUI | ⬜ | **P3** | M | Thấp |

### Watchlist (chưa vào top 10)

`root` / `unroot` / `remount` / `disable-verity` (mạnh nhưng rủi ro; chỉ userdebug),
`adb sideload`, `bugreport`, `jdwp`, `emu`, `keygen`, `attach`/`detach` USB,
`install-multiple`, `ppp`, `sync`, `server-status`.

## Cách cập nhật

- Đánh dấu ✅ khi tính năng đã có trên bản phát hành.
- Mỗi mục top 10 chỉ được chuyển sang ✅ khi có test tương ứng trong test suite.
- Khi thêm mục mới, cập nhật bảng **Tổng quan trạng thái** và giữ tối đa 10 mục trong top 10; phần còn lại xuống **Watchlist**.
