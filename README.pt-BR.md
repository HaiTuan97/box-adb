# box-adb

**ADB, reescrito em Rust. Até 823× mais rápido.**

> Sim, o benchmark é injusto. Assim como esperar 2.4 segundos por um dump de UI.

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× melhor caso`

[English](README.md) · [Tiếng Việt](README.vi.md) · [简体中文](README.zh-CN.md) · [繁體中文 (香港)](README.zh-HK.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · **Português** · [Bahasa Indonesia](README.id.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [Русский](README.ru.md) · [हिन्दी](README.hi.md) · [ภาษาไทย](README.th.md) · [العربية](README.ar.md) · [Changelog](CHANGELOG.md)

> **Aviso** — `box-adb` ainda não é open source. Por enquanto, experimente em um ambiente sandbox e diga quais recursos você gostaria de ver a seguir.

![box-adb — Reescrevemos o ADB em Rust. Até 823× mais rápido.](pr-images/box-adb-pr-1-benchmark_pt.png)

## O que é o box-adb?

`box-adb` é um cliente ADB e kit de automação de dispositivos em Rust puro. Ele fala o protocolo ADB padrão através do servidor ADB já em execução na máquina (`127.0.0.1:5037`) — sem substituir o daemon — e vem em quatro formatos: biblioteca Rust, CLI, servidor MCP para agentes de IA e espelho de tela.

Feito para equipes que controlam celulares Android reais a partir de um Mac: Pixel 5 (`redfin`, Android 14) e Galaxy Z Fold 3 (`q2q`, Android 15).

## Destaques

- **Um núcleo, três interfaces** — biblioteca, CLI e servidor MCP compartilham exatamente o mesmo comportamento.
- **Apelidos de dispositivos** — use `pixel5` / `zfold3` em vez de seriais longos.
- **UI estruturada** — faça snapshot da árvore de UI, encontre um nó e toque / deslize / segure sem adivinhar coordenadas.
- **Entrada direta de texto** — texto com acentuação, emojis e múltiplos idiomas entra em UTF-8 puro.
- **Captura ultrarrápida** — 1.51 ms em cache (14.97–67.78 ms ao vivo) para 720p.
- **Transferência bidirecional** — push, pull e listagem de diretórios.
- **Gestão de apps** — instalar, desinstalar, abrir e forçar parada.
- **Sessões ADB limpas** — forwards e reverses são limpos automaticamente ao encerrar.
- **Logcat e pareamento Wi-Fi** direto no CLI e MCP.
- **Espelho de tela** com entrada no `box-mirror`.
- **Observador de dispositivos** — a lista atualiza automaticamente ao conectar ou remover aparelhos.

## Benchmark

Medido ao vivo via USB no **Galaxy Z Fold 3 (Android 15)** e **Pixel 5 (Android 14)** em 2026-12-21. Tabelas completas: [`BENCHMARK.md`](BENCHMARK.md) · [`BENCHMARK.vi.md`](BENCHMARK.vi.md).

| Tarefa | adb / scrcpy 5.1 | box-adb v0.2.0 | Ganho |
| :--- | ---: | ---: | ---: |
| Captura 720p (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| Snapshot da árvore UI (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| Reconexão de sessão (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| Toque e teclado (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 2 celulares em paralelo: captura | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 2 celulares em paralelo: fluxo 10 ops | 4,179.16 ms | **44.48 ms** | **94.0×** |

**Até 823× mais rápido** em um aparelho e **94× mais rápido** operando os dois simultaneamente (`4.18 s → 44.5 ms`).

![Controvérsia e detalhes — O usuário sente o lag.](pr-images/box-adb-pr-2-controversy_pt.png)

## Comparação de recursos

![Comparação — adb vs scrcpy vs box-adb](pr-images/box-adb-pr-3-comparison_pt.png)

| Recurso | adb | scrcpy | box-adb |
| :--- | :---: | :---: | :---: |
| Espelhamento + mouse/teclado | Não | Sim | Sim (`box-mirror`) |
| Árvore UI estruturada | Limitado (XML bruto) | Não | Sim |
| Buscar e tocar por nó UI | Não | Não | Sim |
| Eventos de tecla | Sim | Sim | Sim |
| Swipe / toque longo | Sim | Sim | Sim |
| Entrada Unicode e UTF-8 | Limitado | Sim (área de transf.) | Sim |
| Captura de tela | Sim | Não | Sim |
| Gestão de apps | Sim | Limitado (APK) | Sim |
| Transferência bidirecional | Sim | Limitado (APK) | Sim |
| Port forward / reverse | Sim | Via adb | Sim |
| Logcat | Sim | Não | Sim |
| Pareamento Wi-Fi | Sim | Via adb | Sim |
| Apelidos de dispositivos | Não | Não | Sim |
| Controle multi-dispositivo | Sim (serial) | Sim (serial) | Sim (apelido ou serial) |
| API para Agentes (MCP) | Não | Não | Sim |

## Início rápido

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

### Comandos do dia a dia

```sh
box-adb device devices
box-adb device alias set pixel5 08101FDD4000BP
box-adb device status pixel5
box-adb device apps
box-adb device launch com.instagram.barcelona pixel5
box-adb device type "Xin chào 👋" pixel5
box-adb device dump-ui pixel5
box-adb mcp
```

## Servidor MCP (30 ferramentas)

- **Dispositivos** (5): `box_device_list`, `box_device_status`, `box_device_pair`, `box_device_connect`, `box_device_disconnect`
- **UI** (7): `box_ui_snapshot`, `box_ui_find`, `box_ui_tap`, `box_key`, `box_text`, `box_swipe`, `box_long_press`
- **Tela** (2): `box_screenshot`, `box_screen`
- **Apps** (5): `box_device_apps`, `box_device_launch`, `box_device_force_stop`, `box_app_install`, `box_app_uninstall`
- **Arquivos** (3): `box_fs_list`, `box_fs_pull`, `box_fs_push`
- **Shell e sistema** (5): `box_shell`, `box_shell_ro`, `box_intent`, `box_clipboard`, `box_logcat`
- **Portas** (3): `box_reverse_list`, `box_reverse_add`, `box_reverse_remove`

## Documentação e Licença

- [`CHANGELOG.md`](CHANGELOG.md) · [`CLI_MATRIX.md`](CLI_MATRIX.md) · [`BENCHMARK.md`](BENCHMARK.md) · [NOTICE](NOTICE)

`box-adb` é copyright © Bizbox Asia.
