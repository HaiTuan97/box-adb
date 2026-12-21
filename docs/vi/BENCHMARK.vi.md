# Kết quả Benchmark `box-adb` v0.2.0

[English](../BENCHMARK.md) | [Tiếng Việt](BENCHMARK.vi.md)

- **Phiên bản:** `box-adb v0.2.0` (CLI gọn nhẹ `2.7 MB`, không phụ thuộc FFmpeg ngoài)
- **Thiết bị đo thực tế (USB):**
  - **Samsung Galaxy Z Fold 3** (Android 15)
  - **Google Pixel 5** (Android 14)
- **Máy đo:** Intel macOS (trạng thái rảnh tải)
- **Phương pháp:** Lấy trung vị (median) sau các vòng làm nóng (`adb` và `scrcpy 5.1` được đo trước trên máy hoàn toàn sạch, không chạy nền `box-adb`).
- **Cập nhật:** 2026-12-21

---

## Điểm nổi bật

| Hạng mục đo | `adb` / `scrcpy 5.1` | `box-adb v0.2.0` | Tăng tốc |
| :--- | ---: | ---: | ---: |
| **Chụp màn hình 720p** (Z Fold 3) | `1,243.35 ms` | **`1.51 ms`** | **823.4×** |
| **Đọc cây UI** (Z Fold 3) | `2,418.38 ms` | **`3.82 ms`** | **633.1×** |
| **Kết nối lại phiên** (Pixel 5) | `783.75 ms` | **`2.05 ms`** | **382.3×** |
| **Chạm màn hình** (Z Fold 3) | `173.45 ms` | **`1.17 ms`** | **148.2×** |
| **Gửi phím điều khiển** (Z Fold 3) | `172.32 ms` | **`1.18 ms`** | **146.0×** |
| **Chạy song song 2 máy — Chuỗi 10 lệnh** | `4,179.16 ms` | **`44.48 ms`** | **94.0×** |

---

## 1. Đo đơn máy — Samsung Galaxy Z Fold 3 (Android 15)

| Thao tác | `adb` / `scrcpy 5.1` | `box-adb` CLI | `box-adb` AI / MCP | Tăng tốc tối đa |
| :--- | ---: | ---: | ---: | ---: |
| **Chụp màn hình 720p (khung hình sẵn)** | `1,243.35 ms` | **`1.51 ms`** | — | **823.4×** |
| **Đọc cây UI** | `2,418.38 ms` | **`12.65 ms`** | **`3.82 ms`** | **633.1×** |
| **Kết nối lại phiên** | `978.55 ms` *(scrcpy 5.1)* | **`3.55 ms`** | — | **275.6×** |
| **Chạm màn hình** | `173.45 ms` | **`1.17 ms`** | `2.85 ms` | **148.2×** |
| **Gửi phím điều khiển** | `172.32 ms` | **`1.18 ms`** | `5.92 ms` | **146.0×** |
| **Liệt kê thiết bị** | `71.50 ms` | **`1.37 ms`** | **`0.67 ms`** | **106.7×** |
| **Chạy lệnh shell `getprop`** | `119.23 ms` | — | **`2.08 ms`** | **57.3×** |
| **Chụp màn hình 720p (chụp trực tiếp)** | `1,243.35 ms` | **`67.78 ms`** | **`60.07 ms`** | **20.7×** |
| **Đọc clipboard** | Không hỗ trợ | **`4.96 ms`** | — | — |

---

## 2. Đo đơn máy — Google Pixel 5 (Android 14)

| Thao tác | `adb` / `scrcpy 5.1` | `box-adb` CLI | `box-adb` AI / MCP | Tăng tốc tối đa |
| :--- | ---: | ---: | ---: | ---: |
| **Đọc cây UI** | `2,185.26 ms` | **`8.20 ms`** | **`4.91 ms`** | **445.1×** |
| **Kết nối lại phiên** | `783.75 ms` *(scrcpy 5.1)* | **`2.05 ms`** | — | **382.3×** |
| **Chụp màn hình 720p (khung hình sẵn)** | `546.07 ms` | **`1.52 ms`** | — | **359.3×** |
| **Liệt kê thiết bị** | `62.09 ms` | **`1.42 ms`** | **`0.67 ms`** | **92.7×** |
| **Gửi phím điều khiển** | `104.81 ms` | **`1.20 ms`** | `4.21 ms` | **87.3×** |
| **Chạm màn hình** | `96.51 ms` | **`1.21 ms`** | `3.38 ms` | **79.8×** |
| **Chạy lệnh shell `getprop`** | `86.52 ms` | — | **`1.43 ms`** | **60.5×** |
| **Chụp màn hình 720p (chụp trực tiếp)** | `546.07 ms` | **`16.77 ms`** | **`14.97 ms`** | **36.5×** |
| **Đọc clipboard** | Không hỗ trợ | **`3.78 ms`** | — | — |

---

## 3. Chạy song song cả 2 máy cùng lúc (Pixel 5 + Galaxy Z Fold 3)

Tổng thời gian hoàn tất thao tác đồng thời trên **cả 2 điện thoại cùng một lúc**:

| Tác vụ song song (2 máy cùng lúc) | `adb` (2 tiến trình song song) | `box-adb v0.2.0` (song song) | Tăng tốc |
| :--- | ---: | ---: | ---: |
| **Chụp màn hình cả 2 máy (khung hình sẵn)** | `1,187.30 ms` | **`10.53 ms`** | **112.8×** |
| **Gửi phím cả 2 máy** | `194.71 ms` | **`1.73 ms`** | **112.5×** |
| **Chạm màn hình cả 2 máy** | `160.64 ms` | **`1.72 ms`** | **93.4×** |
| **Đọc cây UI cả 2 máy** | `2,429.29 ms` | **`29.13 ms`** | **83.4×** |
| **Chụp màn hình cả 2 máy (chụp trực tiếp)** | `1,187.30 ms` | **`108.05 ms`** | **11.0×** |
| **Trọn chuỗi 5 bước × 2 máy = 10 lệnh** *(devices + tap + key + UI + screenshot, khung sẵn)* | `4,179.16 ms` | **`44.48 ms`** | **94.0×** |
| **Trọn chuỗi 5 bước × 2 máy = 10 lệnh** *(devices + tap + key + UI + screenshot, trực tiếp)* | `4,179.16 ms` | **`126.70 ms`** | **33.0×** |

---

## 4. Kích thước & nền tảng (`v0.1.0` → `v0.2.0`)

| Chỉ số | `box-adb v0.1.0` | `box-adb v0.2.0` | Thay đổi |
| :--- | ---: | ---: | ---: |
| **Dung lượng CLI** | `4.5 MB` | **`2.7 MB`** | **Nhẹ hơn 40%** |
| **Phụ thuộc FFmpeg ngoài** | Không | **Không** | Không lỗi thiếu thư viện |
| **Hệ điều hành hỗ trợ** | macOS + Android | **macOS · Windows · Linux + Android** | Đa nền tảng |
| **Công cụ AI Agent tích hợp** | 25 | **30** | Dùng ngay không cần cài thêm |
