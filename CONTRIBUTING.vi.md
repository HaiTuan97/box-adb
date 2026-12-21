# Đóng góp cho box-adb

[English](CONTRIBUTING.md) · **Tiếng Việt**

Cảm ơn bạn đã thử nghiệm **box-adb** và giúp công cụ chạy nhanh, ổn định hơn trên macOS, Linux, Windows và các thiết bị Android.

> **Lưu ý** — `box-adb` hiện chưa open source. Trong khi mã nguồn lõi vẫn đang đóng, chúng tôi rất hoan nghênh các báo lỗi, phản hồi tương thích thiết bị, đề xuất tính năng, kết quả benchmark và Pull Request cho tài liệu, trình cài đặt cũng như bản dịch.

---

## Các hình thức đóng góp

### 1. Báo lỗi & Tương thích thiết bị
Nếu gặp lỗi crash, treo hoặc kết quả sai lệch, vui lòng mở issue kèm theo:
- **Hệ điều hành & Kiến trúc:** ví dụ macOS (Intel / Apple Silicon), Linux (distro/kernel) hoặc Windows 11.
- **Phiên bản:** kết quả chạy `box-adb --box-version` và `adb version`.
- **Thiết bị Android:** tên máy, phiên bản Android (ví dụ Pixel 5 / Android 14, Galaxy Z Fold 3 / Android 15) và kiểu kết nối (USB hoặc Wi-Fi).
- **Cách tái hiện:** câu lệnh hoặc lời gọi MCP tool chính xác, kèm kết quả thực tế so với kỳ vọng.

### 2. Đề xuất tính năng & Benchmark
- Chia sẻ các tác vụ mà `adb` hoặc `scrcpy` vẫn còn chậm/bất tiện, hoặc các công cụ MCP mà AI agent của bạn đang cần.
- Nếu bạn chạy đối chiếu theo [`BENCHMARK.vi.md`](BENCHMARK.vi.md) trên dòng máy Android khác, hãy chia sẻ cấu hình máy và số đo qua issue.

### 3. Tài liệu, Trình cài đặt & Bản dịch
Chào đón các Pull Request cho:
- Sửa lỗi chính tả, bổ sung ví dụ hoặc cải thiện [`CLI_MATRIX.vi.md`](CLI_MATRIX.vi.md) / [`install.sh`](install.sh) / [`install.ps1`](install.ps1).
- Cập nhật hoặc bổ sung các file `README.<lang>.md`, đảm bảo giữ nguyên cờ lệnh, số phiên bản (`v0.2.0`) và số liệu benchmark đồng nhất với [`README.md`](README.md).

---

## Quy ước phát triển (Dành cho Maintainer)

Đối với thành viên có quyền truy cập mã nguồn workspace:

- **Toolchain:** Rust `1.88+` (`edition = "2024"`).
- **8 Crate trong workspace:** `box-device-proto`, `box-adb`, `box-device-client`, `box-ui-tree`, `box-device-agent`, `box-device-cli`, `box-mirror`, `box-device-mcp`.
- **Lints:** `unsafe_op_in_unsafe_fn = "deny"` và `clippy::all = "warn"` (cấu hình trong [`Cargo.toml`](Cargo.toml)).

Chạy các bước kiểm tra sau trước khi mở PR:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets
cargo test --workspace
```

Giữ mỗi PR tập trung vào một mục tiêu rõ ràng, cập nhật [`CHANGELOG.md`](CHANGELOG.md) / [`CHANGELOG.vi.md`](CHANGELOG.vi.md) khi có thay đổi hành vi người dùng, và kiểm thử lại trên thiết bị thật (qua ADB server `127.0.0.1:5037`) nếu liên quan đến giao tiếp thiết bị.

---

## Bảo mật & Giấy phép

- **Bảo mật:** Vui lòng báo cáo lỗ hổng bảo mật riêng tư qua email `security@bizbox.asia`, không mở issue công khai.
- **Giấy phép:** Xem [`LICENSE`](LICENSE), [`LICENSE-LGPL-2.1`](LICENSE-LGPL-2.1) và [`NOTICE`](NOTICE) để biết chi tiết ghi nhận các thành phần.
