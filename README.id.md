# box-adb

**ADB ditulis ulang dalam Rust. Hingga 823× lebih cepat.**

> Ya, benchmark ini tidak adil. Sama tidak adilnya menunggu 2.4 detik hanya untuk dump UI.

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× terbaik`

[English](README.md) · [Tiếng Việt](README.vi.md) · [简体中文](README.zh-CN.md) · [繁體中文 (香港)](README.zh-HK.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · **Bahasa Indonesia** · [Français](README.fr.md) · [Deutsch](README.de.md) · [Русский](README.ru.md) · [हिन्दी](README.hi.md) · [ภาษาไทย](README.th.md) · [العربية](README.ar.md) · [Changelog](CHANGELOG.md)

> **Catatan** — `box-adb` belum open source. Untuk saat ini, silakan coba di lingkungan sandbox dan beri tahu fitur apa yang ingin Anda lihat berikutnya.

![box-adb — Kami Menulis Ulang ADB di Rust. Hingga 823× Lebih Cepat.](pr-images/box-adb-pr-1-benchmark_id.png)

## Apa itu box-adb?

`box-adb` adalah klien ADB dan toolkit otomasi perangkat dalam Rust murni. Ia berbicara protokol ADB standar melalui server ADB yang sudah berjalan di mesin Anda (`127.0.0.1:5037`) — tanpa menggantikan daemon — dan hadir dalam empat bentuk: library Rust, CLI, server MCP untuk AI Agent, dan screen mirror.

Dibuat untuk tim yang mengendalikan ponsel Android nyata dari Mac: Pixel 5 (`redfin`, Android 14) dan Galaxy Z Fold 3 (`q2q`, Android 15).

## Keunggulan Utama

- **Satu inti, tiga antarmuka** — library, CLI, dan server MCP berbagi perilaku yang sama persis.
- **Alias perangkat** — gunakan `pixel5` / `zfold3` alih-alih serial panjang.
- **UI terstruktur** — snapshot pohon UI, cari node, lalu ketuk / geser / tekan lama tanpa menebak koordinat.
- **Input teks langsung** — UTF-8 penuh termasuk emoji dan teks multibahasa tanpa acak keyboard.
- **Screenshot kilat** — 1.51 ms dari cache (14.97–67.78 ms langsung) untuk 720p.
- **Transfer file dua arah** — push, pull, dan daftar direktori.
- **Manajemen aplikasi** — pasang, hapus, jalankan, dan hentikan paksa.
- **Sesi ADB rapi** — forward dan reverse otomatis dibersihkan saat sesi berakhir.
- **Logcat & pairing Wi-Fi** langsung di CLI dan MCP.
- **Screen mirror** dengan kontrol input di `box-mirror`.

## Benchmark

Diukur langsung via USB pada **Galaxy Z Fold 3 (Android 15)** & **Pixel 5 (Android 14)** pada 2026-12-21. Tabel lengkap: [`BENCHMARK.md`](BENCHMARK.md) · [`BENCHMARK.vi.md`](BENCHMARK.vi.md).

| Tugas | adb / scrcpy 5.1 | box-adb v0.2.0 | Percepatan |
| :--- | ---: | ---: | ---: |
| Screenshot 720p (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| Snapshot pohon UI (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| Rekoneksi sesi (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| Ketuk & input tombol (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 2 ponsel paralel: screenshot | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 2 ponsel paralel: alur 10-op | 4,179.16 ms | **44.48 ms** | **94.0×** |

![Kontroversi & Catatan — Pengguna Tetap Merasakan Lag.](pr-images/box-adb-pr-2-controversy_id.png)

## Perbandingan Fitur

![Perbandingan Fitur — adb vs scrcpy vs box-adb](pr-images/box-adb-pr-3-comparison_id.png)

## Mulai Cepat

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

### Perintah Harian & Server MCP

```sh
box-adb device devices
box-adb device alias set pixel5 08101FDD4000BP
box-adb device dump-ui pixel5
box-adb mcp
box-adb mirror --serial pixel5
```

## Dokumentasi & Lisensi

- [`CHANGELOG.md`](CHANGELOG.md) · [`CLI_MATRIX.md`](CLI_MATRIX.md) · [`BENCHMARK.md`](BENCHMARK.md) · [NOTICE](NOTICE)

`box-adb` hak cipta © Bizbox Asia.
