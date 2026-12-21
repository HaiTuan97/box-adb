# Nhật ký thay đổi (Changelog)

[English](../CHANGELOG.md) · [Tiếng Việt](CHANGELOG.vi.md) · [简体中文](../zh-CN/CHANGELOG.cn.md) · [繁體中文](../zh-HK/CHANGELOG.hk.md) · [日本語](../ja/CHANGELOG.jp.md) · [Русский](../ru/CHANGELOG.ru.md)

---

## Chưa phát hành

### Tính năng mới
- **Tìm UI trực tiếp trên máy:** `box-adb device find-text <query>` đọc cây accessibility hiện tại qua `findUiNodeJson` thay vì snapshot cache; `tap-text <query>` tìm node và tap tâm trong cùng một kết nối agent.
- **Replay có guard:** step đã ghi có thể mang điều kiện `wait` / `expect` với timeout và chu kỳ poll. `wait` hết hạn thì bỏ qua action; `expect` sai được báo lỗi mà không chạy lại action.
- **Số liệu replay:** summary báo số poll, thời gian chờ và kết quả wait/expect, cả dạng text lẫn `--json`.
- **Dump UI mới:** `box-adb device dump-ui --refresh` buộc đọc lại cây accessibility.

### Cải thiện
- Replay semantic ưu tiên danh tính tổ hợp (id + text/desc) thay vì id container dùng chung như `android:id/title`; chỉ fallback toạ độ khi phần tử đã mất.
- `box-adb record show` in cả guard `wait` / `expect` của từng step.

---

## v0.2.0 — 2026-12-21

### Tính năng mới
- **Một bộ công cụ hợp nhất, gọn nhẹ hơn:** Giảm 40% dung lượng CLI (`2.7 MB`), dễ cài đặt và chạy ngay không cần cấu hình rườm rà.
- **Thay thế trực tiếp `adb` và `scrcpy`:** Giữ nguyên thói quen gõ lệnh quen thuộc, hỗ trợ dùng tên ngắn (alias) cho thiết bị thay vì nhớ mã serial dài.
- **Chiếu màn hình đa nền tảng:** Hỗ trợ đầy đủ **macOS, Windows và Linux** kèm âm thanh — không cần cài thêm FFmpeg ngoài.
- **Điều khiển song song nhiều máy mượt hơn:** Tối ưu tốc độ phản hồi cho cả thao tác đơn máy lẫn chạy đồng thời nhiều điện thoại cùng lúc.
- **Mở rộng bộ công cụ cho AI Agent:** Nâng từ 25 lên **30 công cụ MCP**, bổ sung kết nối Wi-Fi, đọc clipboard và xem log thiết bị.
- **Bổ sung tài liệu & bảng so sánh:** Thêm bảng đối chiếu lệnh `adb` / `scrcpy` / `box-adb` ([`CLI_MATRIX.vi.md`](CLI_MATRIX.vi.md)) và bảng kết quả benchmark song ngữ ([`BENCHMARK.vi.md`](BENCHMARK.vi.md)).

### Cải thiện
- Tăng tốc mạnh cho chụp màn hình, đọc cây UI, chạm/gửi phím và kết nối lại phiên (chi tiết tại [`BENCHMARK.vi.md`](BENCHMARK.vi.md)).
- Nâng cao độ ổn định, bảo mật và khả năng nâng cấp mượt hơn cho thiết bị đã cài bản cũ.
- Cập nhật bộ ảnh giới thiệu mới cho bản `v0.2.0` và bản đóng gói cho macOS, Linux, Windows.

---

## v0.1.0 — 2026-12-20

### Tính năng mới
- **Phiên bản thử nghiệm đầu tiên của `box-adb`:** Bộ công cụ điều khiển Android nhanh hơn qua CLI, MCP cho AI Agent và chiếu màn hình.
- **Điều khiển giao diện & nhập chữ thông minh:** Đọc cây UI có cấu trúc, tìm và thao tác theo nút, gõ trực tiếp tiếng Việt có dấu / Unicode không bị lỗi dấu và chụp màn hình nhanh.
- **Quản lý thiết bị, ứng dụng và tệp tin:** Đặt tên ngắn cho thiết bị, theo dõi cắm/rút máy tự động, truyền file hai chiều, cài/gỡ/mở/dừng ứng dụng và quản lý cổng kết nối.
- **Tích hợp AI Agent:** Hỗ trợ sẵn **25 công cụ MCP**.
- **Phát hành bản dựng đầu tiên** cho macOS, Linux, Windows và tài liệu song ngữ Anh – Việt.
