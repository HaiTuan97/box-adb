# box-adb

**เขียน ADB ใหม่ด้วย Rust เร็วขึ้นสูงสุด 823×**

> ใช่ เบนช์มาร์กนี้ไม่ยุติธรรม เช่นเดียวกับการต้องรอ 2.4 วินาทีเพื่อดึง UI dump

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× สูงสุด`

[English](../../README.md) · [Tiếng Việt](../vi/README.vi.md) · [简体中文](../zh-CN/README.zh-CN.md) · [繁體中文 (香港)](../zh-HK/README.zh-HK.md) · [日本語](../ja/README.ja.md) · [한국어](../ko/README.ko.md) · [Español](../es/README.es.md) · [Português](../pt-BR/README.pt-BR.md) · [Bahasa Indonesia](../id/README.id.md) · [Français](../fr/README.fr.md) · [Deutsch](../de/README.de.md) · [Русский](../ru/README.ru.md) · [हिन्दी](../hi/README.hi.md) · **ภาษาไทย** · [العربية](../ar/README.ar.md) · [Changelog](../CHANGELOG.md)

![box-adb — เราเขียน ADB ใหม่ด้วย Rust เร็วขึ้นสูงสุด 823×](../../pr-images/box-adb-pr-1-benchmark_th.png)

## box-adb คืออะไร?

`box-adb` คือ ADB client และชุดเครื่องมือควบคุมอุปกรณ์อัตโนมัติที่เขียนด้วย Rust ล้วน สื่อสารผ่าน ADB server ที่รันอยู่บนเครื่อง (`127.0.0.1:5037`) โดยไม่แทนที่ daemon เดิม มาพร้อม 4 รูปแบบ: Rust library, CLI, MCP server (30 เครื่องมือสำหรับ AI Agent) และตัวสะท้อนหน้าจอ (`box-mirror`)

## จุดเด่น

- **แกนเดียว สามส่วนติดต่อ** — library, CLI และ MCP server ทำงานเหมือนกันทุกประการ
- **ชื่อเล่นอุปกรณ์** — ใช้ `pixel5` / `zfold3` แทนรหัสซีเรียลยาวๆ
- **UI แบบมีโครงสร้าง** — สแนปช็อต UI tree ค้นหาโหนด แล้วแตะ/ปัดโดยไม่ต้องเดาพิกัด
- **พิมพ์ UTF-8 โดยตรง** — ภาษาไทย เวียดนาม อิโมจิ เข้าตรงเป็น UTF-8 ไม่เพี้ยนจากคีย์บอร์ด
- **แคปจอความเร็วสูง** — 720p แคช 1.51 ms (จับภาพสด 14.97–67.78 ms)

## เบนช์มาร์ก

วัดผลจริงผ่าน USB บน **Galaxy Z Fold 3 (Android 15)** และ **Pixel 5 (Android 14)** เมื่อ 2026-12-21 ตารางฉบับเต็ม: [`BENCHMARK.md`](../BENCHMARK.md) · [`BENCHMARK.vi.md`](../vi/BENCHMARK.vi.md)

| งาน | adb / scrcpy 5.1 | box-adb v0.2.0 | ความเร็วที่เพิ่ม |
| :--- | ---: | ---: | ---: |
| จับภาพหน้าจอ 720p (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| สแนปช็อต UI tree (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| เชื่อมต่อเซสชันใหม่ (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| แตะและป้อนคีย์บอร์ด (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 2 เครื่องพร้อมกัน: แคปจอ | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 2 เครื่องพร้อมกัน: โฟลว์ 10 ขั้น | 4,179.16 ms | **44.48 ms** | **94.0×** |

![ข้อโต้แย้งและรายละเอียด — ผู้ใช้สัมผัสได้แค่ความหน่วง](../../pr-images/box-adb-pr-2-controversy_th.png)

## เปรียบเทียบความสามารถ

![เปรียบเทียบ — adb vs scrcpy vs box-adb](../../pr-images/box-adb-pr-3-comparison_th.png)

## เริ่มต้นใช้งานอย่างรวดเร็ว

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

## เอกสารและสัญญาอนุญาต

- [`CHANGELOG.md`](../CHANGELOG.md) · [`CLI_MATRIX.md`](../CLI_MATRIX.md) · [`BENCHMARK.md`](../BENCHMARK.md) · [NOTICE](../../NOTICE)

`box-adb` ลิขสิทธิ์ © Bizbox.asia
