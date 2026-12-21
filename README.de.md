# box-adb

**ADB, in Rust neu geschrieben. Bis zu 823× schneller.**

> Ja, der Benchmark ist unfair. Genau wie 2,4 Sekunden auf einen UI-Dump zu warten.

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× Bestwert`

[English](README.md) · [Tiếng Việt](README.vi.md) · [简体中文](README.zh-CN.md) · [繁體中文 (香港)](README.zh-HK.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Bahasa Indonesia](README.id.md) · [Français](README.fr.md) · **Deutsch** · [Русский](README.ru.md) · [हिन्दी](README.hi.md) · [ภาษาไทย](README.th.md) · [العربية](README.ar.md) · [Changelog](CHANGELOG.md)

> **Hinweis** — `box-adb` ist noch nicht Open Source. Probieren Sie es gerne in einer Sandbox aus und teilen Sie uns mit, welche Features Sie sich als Nächstes wünschen.

![box-adb — Wir haben ADB in Rust neu gebaut. Bis zu 823× schneller.](pr-images/box-adb-pr-1-benchmark_de.png)

## Was ist box-adb?

`box-adb` ist ein reiner Rust-ADB-Client und ein Toolkit für Geräteautomatisierung. Es spricht das Standard-ADB-Protokoll über den bereits laufenden ADB-Server (`127.0.0.1:5037`) — ohne den Daemon zu ersetzen — und erscheint in vier Formen: Rust-Bibliothek, Host-CLI, MCP-Server für KI-Agenten (30 Tools) und Screen-Mirror (`box-mirror`).

## Highlights

- **Ein Kern, drei Frontends** — Bibliothek, CLI und MCP-Server teilen exakt dasselbe Verhalten.
- **Geräte-Aliase** — `pixel5` / `zfold3` statt langer Seriennummern.
- **Strukturierte UI** — UI-Baum erfassen, Knoten finden und ohne Koordinatenraten tippen/wischen.
- **Direkte UTF-8-Eingabe** — Umlaute, Akzente, Emojis und Mehrsprachigkeit ohne Tastaturfehler.
- **Schnelle Screenshots** — 1.51 ms aus dem Cache (14.97–67.78 ms live) bei 720p.

## Benchmark

Live über USB auf **Galaxy Z Fold 3 (Android 15)** & **Pixel 5 (Android 14)** am 2026-12-21 gemessen. Vollständige Tabellen: [`BENCHMARK.md`](BENCHMARK.md) · [`BENCHMARK.vi.md`](BENCHMARK.vi.md).

| Aufgabe | adb / scrcpy 5.1 | box-adb v0.2.0 | Faktor |
| :--- | ---: | ---: | ---: |
| 720p Screenshot (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| UI-Baum-Snapshot (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| Session-Reconnect (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| Tap & Tastatureingabe (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 2 Geräte parallel: Screenshot | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 2 Geräte parallel: 10-Op-Flow | 4,179.16 ms | **44.48 ms** | **94.0×** |

![Kontroverse & Kleingedrucktes — Nutzer spüren die Latenz.](pr-images/box-adb-pr-2-controversy_de.png)

## Funktionsvergleich

![Funktionsvergleich — adb vs scrcpy vs box-adb](pr-images/box-adb-pr-3-comparison_de.png)

## Schnellstart

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

## Dokumentation & Lizenz

- [`CHANGELOG.md`](CHANGELOG.md) · [`CLI_MATRIX.md`](CLI_MATRIX.md) · [`BENCHMARK.md`](BENCHMARK.md) · [NOTICE](NOTICE)

`box-adb` ist Copyright © Bizbox Asia.
