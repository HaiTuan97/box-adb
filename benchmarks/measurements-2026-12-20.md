# Nhật ký đo từng hàm ngày 2026-12-20

Chốt số liệu lúc **04:42:19 +0700** trên macOS 15.8.3, Intel Core i9-9980HK (x86_64). Rust 1.100.0 dùng `-C opt-level=3`. Apple Clang 17 dùng `-O3`.

[CSV](./measurements-2026-12-20.csv) lưu p10, p50 và p90 theo từng hàm, bộ dữ liệu, phương án và lượt đo. `old` là mốc trước chỉnh sửa.

## Trạng thái từng lượt

| Lượt | Đồng hồ | Số dòng đã ghi | Trạng thái lúc chốt |
|---|---|---:|---|
| `rust-cpu-1` | CPU của luồng | 126/126 | Đủ tất cả bộ dữ liệu |
| `c-cpu-1` | CPU của luồng | 40/40 | Đủ tất cả bộ dữ liệu |
| `rust-cpu-2` | CPU của luồng | 126/126 | Đủ tất cả bộ dữ liệu |
| `c-cpu-2` | CPU của luồng | 40/40 | Đủ tất cả bộ dữ liệu |
| `rust-1` | Thời gian thực | 84/126 | Lượt thăm dò dở dang, tải nền cao |

## Phương pháp tính

- Mỗi phương án chạy 2 vòng khởi động và 15 vòng ghi số liệu. Thứ tự phương án được xoay và đảo chiều giữa các vòng. `ns/op = tổng thời gian của đoạn đo (ns) / số lần thực hiện`.
- Hệ số tăng tốc cho từng bộ dữ liệu là `p50_old / p50_phương_án`. Hệ số của cả hàm là trung bình nhân của các hệ số theo bộ dữ liệu, mỗi bộ có trọng số bằng nhau.
- Một thao tác là một lần gọi hàm đối với Rust. Với H.264, một thao tác quét hết bộ dữ liệu để liệt kê tất cả mã đầu. Mẫu H.264 dùng video thử tạo bằng FFmpeg và libx264 (720 × 1280, 30 fps, 45 khung) cùng các bộ dữ liệu tổng hợp.
- Hai lượt Rust dùng cách tạo hàng đợi quấn vòng khác nhau, nằm ngoài phần tính thời gian. Số đo CPU thể hiện chi phí trên máy host. Độ trễ USB, thời gian giải mã video và FPS không thuộc phép đo này.

## Kết quả theo lượt CPU

Bảng xếp hạng bên dưới dùng trọn bộ dữ liệu của từng hàm. Lượt thời gian thực được lưu riêng theo cột `timer` và nằm ngoài bảng xếp hạng CPU.

| Lượt | Hàm | Phương án dẫn đầu trong lượt | Bộ dữ liệu | Tăng tốc trung bình nhân | Khoảng tăng tốc theo bộ |
|---|---|---|---:|---:|---:|
| `rust-cpu-1` | `AudioRingBuffer::push_pcm` | `drain_extend` | 4 | 22.72× | 8.97–35.14× |
| `rust-cpu-1` | `AudioRingBuffer::pop_into` | `split_drain` | 4 | 11.98× | 8.69–17.23× |
| `rust-cpu-1` | `draw_quick_bar` | `fill_zones_then_mark` | 5 | 85.58× | 71.32–95.43× |
| `rust-cpu-1` | `decode_ui_bin` | `cursor_fixed` | 5 | 1.16× | 1.06–1.63× |
| `c-cpu-1` | `find_start_code` | `memchr_one` | 5 | 5.24× | 1.58–10.03× |
| `rust-cpu-2` | `AudioRingBuffer::push_pcm` | `drain_extend` | 4 | 21.89× | 8.26–37.55× |
| `rust-cpu-2` | `AudioRingBuffer::pop_into` | `split_drain` | 4 | 10.85× | 9.25–12.78× |
| `rust-cpu-2` | `draw_quick_bar` | `segments_row_copy` | 5 | 83.76× | 67.23–97.87× |
| `rust-cpu-2` | `decode_ui_bin` | `cursor_fixed` | 5 | 1.16× | 1.04–1.59× |
| `c-cpu-2` | `find_start_code` | `memchr_one` | 5 | 5.29× | 1.95–10.17× |
