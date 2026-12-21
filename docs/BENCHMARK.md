# `box-adb` v0.2.0 Benchmark Results

[English](BENCHMARK.md) | [Tiếng Việt](vi/BENCHMARK.vi.md)

- **Release:** `box-adb v0.2.0` (`2.7 MB` standalone CLI, zero external FFmpeg dependency)
- **Devices tested (USB):**
  - **Samsung Galaxy Z Fold 3** (Android 15)
  - **Google Pixel 5** (Android 14)
- **Host:** Intel macOS (idle host)
- **Methodology:** Median wall-clock time across repeated live runs after warm-up (`adb` & `scrcpy 5.1` measured cleanly first with no background `box-adb` process running).
- **Updated:** 2026-12-21

---

## Highlights

| Benchmark | `adb` / `scrcpy 5.1` | `box-adb v0.2.0` | Speedup |
| :--- | ---: | ---: | ---: |
| **720p Screenshot** (Z Fold 3) | `1,243.35 ms` | **`1.51 ms`** | **823.4×** |
| **UI Tree Snapshot** (Z Fold 3) | `2,418.38 ms` | **`3.82 ms`** | **633.1×** |
| **Session Reconnect** (Pixel 5) | `783.75 ms` | **`2.05 ms`** | **382.3×** |
| **Tap Screen** (Z Fold 3) | `173.45 ms` | **`1.17 ms`** | **148.2×** |
| **Key Input** (Z Fold 3) | `172.32 ms` | **`1.18 ms`** | **146.0×** |
| **2 Devices in Parallel — Full 10-Op Workflow** | `4,179.16 ms` | **`44.48 ms`** | **94.0×** |

---

## 1. Single Device — Samsung Galaxy Z Fold 3 (Android 15)

| Operation | `adb` / `scrcpy 5.1` | `box-adb` CLI | `box-adb` AI / MCP | Best Speedup |
| :--- | ---: | ---: | ---: | ---: |
| **720p Screenshot (cached frame)** | `1,243.35 ms` | **`1.51 ms`** | — | **823.4×** |
| **UI Tree Snapshot** | `2,418.38 ms` | **`12.65 ms`** | **`3.82 ms`** | **633.1×** |
| **Session Reconnect** | `978.55 ms` *(scrcpy 5.1)* | **`3.55 ms`** | — | **275.6×** |
| **Tap Screen** | `173.45 ms` | **`1.17 ms`** | `2.85 ms` | **148.2×** |
| **Key Input** | `172.32 ms` | **`1.18 ms`** | `5.92 ms` | **146.0×** |
| **List Devices** | `71.50 ms` | **`1.37 ms`** | **`0.67 ms`** | **106.7×** |
| **Shell `getprop`** | `119.23 ms` | — | **`2.08 ms`** | **57.3×** |
| **720p Screenshot (live capture)** | `1,243.35 ms` | **`67.78 ms`** | **`60.07 ms`** | **20.7×** |
| **Read Clipboard** | Not supported | **`4.96 ms`** | — | — |

---

## 2. Single Device — Google Pixel 5 (Android 14)

| Operation | `adb` / `scrcpy 5.1` | `box-adb` CLI | `box-adb` AI / MCP | Best Speedup |
| :--- | ---: | ---: | ---: | ---: |
| **UI Tree Snapshot** | `2,185.26 ms` | **`8.20 ms`** | **`4.91 ms`** | **445.1×** |
| **Session Reconnect** | `783.75 ms` *(scrcpy 5.1)* | **`2.05 ms`** | — | **382.3×** |
| **720p Screenshot (cached frame)** | `546.07 ms` | **`1.52 ms`** | — | **359.3×** |
| **List Devices** | `62.09 ms` | **`1.42 ms`** | **`0.67 ms`** | **92.7×** |
| **Key Input** | `104.81 ms` | **`1.20 ms`** | `4.21 ms` | **87.3×** |
| **Tap Screen** | `96.51 ms` | **`1.21 ms`** | `3.38 ms` | **79.8×** |
| **Shell `getprop`** | `86.52 ms` | — | **`1.43 ms`** | **60.5×** |
| **720p Screenshot (live capture)** | `546.07 ms` | **`16.77 ms`** | **`14.97 ms`** | **36.5×** |
| **Read Clipboard** | Not supported | **`3.78 ms`** | — | — |

---

## 3. Dual-Device Parallel Run (Pixel 5 + Galaxy Z Fold 3 Simultaneously)

Total wall-clock time to complete each operation across **both phones at the same time**:

| Parallel Operation (2 Devices Simultaneously) | `adb` (2 parallel processes) | `box-adb v0.2.0` (parallel) | Speedup |
| :--- | ---: | ---: | ---: |
| **Screenshot Both Phones (cached frame)** | `1,187.30 ms` | **`10.53 ms`** | **112.8×** |
| **Key Input Both Phones** | `194.71 ms` | **`1.73 ms`** | **112.5×** |
| **Tap Both Phones** | `160.64 ms` | **`1.72 ms`** | **93.4×** |
| **UI Tree Snapshot Both Phones** | `2,429.29 ms` | **`29.13 ms`** | **83.4×** |
| **Screenshot Both Phones (live capture)** | `1,187.30 ms` | **`108.05 ms`** | **11.0×** |
| **Full 5-Step Workflow × 2 Phones = 10 Ops** *(devices + tap + key + UI + screenshot, cached)* | `4,179.16 ms` | **`44.48 ms`** | **94.0×** |
| **Full 5-Step Workflow × 2 Phones = 10 Ops** *(devices + tap + key + UI + screenshot, live)* | `4,179.16 ms` | **`126.70 ms`** | **33.0×** |

---

## 4. Packaging & Footprint (`v0.1.0` → `v0.2.0`)

| Metric | `box-adb v0.1.0` | `box-adb v0.2.0` | Change |
| :--- | ---: | ---: | ---: |
| **CLI Binary Size** | `4.5 MB` | **`2.7 MB`** | **-40% smaller** |
| **External FFmpeg Required** | No | **No** | Zero broken DLLs |
| **Supported Platforms** | macOS + Android | **macOS · Windows · Linux + Android** | Cross-platform |
| **Built-in AI Agent Tools** | 25 | **30** | Ready out of the box |
