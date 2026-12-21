# box-adb

**ADB, réécrit en Rust. Jusqu'à 823× plus rapide.**

> Oui, le benchmark est injuste. Tout comme attendre 2.4 secondes pour un dump UI.

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× max`

[English](README.md) · [Tiếng Việt](README.vi.md) · [简体中文](README.zh-CN.md) · [繁體中文 (香港)](README.zh-HK.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Bahasa Indonesia](README.id.md) · **Français** · [Deutsch](README.de.md) · [Русский](README.ru.md) · [हिन्दी](README.hi.md) · [ภาษาไทย](README.th.md) · [العربية](README.ar.md) · [Changelog](CHANGELOG.md)

> **Note** — `box-adb` n'est pas encore open source. Testez-le librement en sandbox et dites-nous quelles fonctionnalités vous souhaitez ensuite.

![box-adb — Nous avons réécrit ADB en Rust. Jusqu'à 823× plus rapide.](pr-images/box-adb-pr-1-benchmark_fr.png)

## Qu'est-ce que box-adb ?

`box-adb` est un client ADB et kit d'automatisation d'appareils en Rust pur. Il parle le protocole ADB standard via le serveur ADB déjà actif (`127.0.0.1:5037`) sans remplacer le démon, et se décline en bibliothèque Rust, CLI, serveur MCP (30 outils pour agents IA) et miroir d'écran (`box-mirror`).

## Points forts

- **Un cœur, trois interfaces** — bibliothèque, CLI et serveur MCP partagent le même comportement.
- **Alias d'appareils** — utilisez `pixel5` / `zfold3` au lieu de longs numéros de série.
- **UI structurée** — capturez l'arbre UI, trouvez un nœud et cliquez sans deviner les coordonnées.
- **Saisie directe UTF-8** — accents, emojis et textes multilingues sans déformation clavier.
- **Capture 720p ultra-rapide** — 1.51 ms en cache (14.97–67.78 ms en direct).

## Benchmark

Mesuré via USB sur **Galaxy Z Fold 3 (Android 15)** & **Pixel 5 (Android 14)** le 2026-12-21. Tableaux complets : [`BENCHMARK.md`](BENCHMARK.md) · [`BENCHMARK.vi.md`](BENCHMARK.vi.md).

| Tâche | adb / scrcpy 5.1 | box-adb v0.2.0 | Gain |
| :--- | ---: | ---: | ---: |
| Capture 720p (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| Snapshot arbre UI (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| Reconnexion session (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| Tactile & clavier (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 2 téléphones : capture | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 2 téléphones : flux 10 ops | 4,179.16 ms | **44.48 ms** | **94.0×** |

![Controverse & précisions — L'utilisateur subit la latence.](pr-images/box-adb-pr-2-controversy_fr.png)

## Comparaison des fonctionnalités

![Comparaison — adb vs scrcpy vs box-adb](pr-images/box-adb-pr-3-comparison_fr.png)

## Démarrage rapide

**macOS & Linux :**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell) :**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

## Documentation & Licence

- [`CHANGELOG.md`](CHANGELOG.md) · [`CLI_MATRIX.md`](CLI_MATRIX.md) · [`BENCHMARK.md`](BENCHMARK.md) · [NOTICE](NOTICE)

`box-adb` est copyright © Bizbox Asia.
