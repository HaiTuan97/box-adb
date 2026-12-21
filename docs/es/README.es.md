# box-adb

**ADB, reescrito en Rust. Hasta 823× más rápido.**

> Sí, el benchmark es injusto. Igual que esperar 2.4 segundos por un volcado de UI.

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× mejor caso`

[English](../../README.md) · [Tiếng Việt](../vi/README.vi.md) · [简体中文](../zh-CN/README.zh-CN.md) · [繁體中文 (香港)](../zh-HK/README.zh-HK.md) · [日本語](../ja/README.ja.md) · [한국어](../ko/README.ko.md) · **Español** · [Português](../pt-BR/README.pt-BR.md) · [Bahasa Indonesia](../id/README.id.md) · [Français](../fr/README.fr.md) · [Deutsch](../de/README.de.md) · [Русский](../ru/README.ru.md) · [हिन्दी](../hi/README.hi.md) · [ภาษาไทย](../th/README.th.md) · [العربية](../ar/README.ar.md) · [Changelog](../CHANGELOG.md)

![box-adb — Reescribimos ADB en Rust. Hasta 823× más rápido.](../../pr-images/box-adb-pr-1-benchmark_es.png)

## ¿Qué es box-adb?

`box-adb` es un cliente ADB y kit de automatización de dispositivos escrito en Rust puro. Se comunica mediante el protocolo ADB estándar a través del servidor ADB que ya corre en tu máquina (`127.0.0.1:5037`) — no reemplaza al daemon — y se entrega en cuatro formatos: biblioteca Rust, CLI, servidor MCP para agentes IA y espejo de pantalla.

Diseñado para equipos que controlan teléfonos Android reales desde un Mac: Pixel 5 (`redfin`, Android 14) y Galaxy Z Fold 3 (`q2q`, Android 15).

## Puntos destacados

- **Un núcleo, tres interfaces** — la biblioteca, el CLI y el servidor MCP comparten exactamente el mismo comportamiento.
- **Alias de dispositivos** — usa `pixel5` / `zfold3` en lugar de números de serie largos; los seriales siguen funcionando.
- **UI estructurada** — captura el árbol de UI, busca un nodo y haz tap / swipe / pulsación larga sin adivinar coordenadas.
- **Entrada directa de texto** — texto con diacríticos, emojis y múltiples idiomas entra directamente como UTF-8 sin distorsión del teclado.
- **Capturas ultra rápidas** — 1.51 ms en caché (14.97–67.78 ms en vivo) para un cuadro 720p.
- **Archivos bidireccionales** — push, pull y listado de directorios.
- **Gestión de apps** — instalar, desinstalar, abrir y forzar detención.
- **Sesiones ADB limpias** — los reenvíos `forward` y `reverse` se limpian automáticamente al cerrar la sesión.
- **Logcat y emparejamiento Wi-Fi** integrados en el CLI y el servidor MCP.
- **Espejo de pantalla** con entrada en `box-mirror`.
- **Monitor de dispositivos** — la lista se actualiza sola al conectar o desconectar teléfonos.

## Benchmark

Medido en vivo por USB en **Galaxy Z Fold 3 (Android 15)** y **Pixel 5 (Android 14)** el 2026-12-21. Menor es mejor. Tablas completas: [`BENCHMARK.md`](../BENCHMARK.md) · [`BENCHMARK.vi.md`](../vi/BENCHMARK.vi.md).

| Tarea | adb / scrcpy 5.1 | box-adb v0.2.0 | Aceleración |
| :--- | ---: | ---: | ---: |
| Captura 720p (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| Snapshot del árbol UI (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| Reconexión de sesión (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| Toque y teclado (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 2 teléfonos en paralelo: captura | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 2 teléfonos en paralelo: flujo de 10 ops | 4,179.16 ms | **44.48 ms** | **94.0×** |

**Hasta 823× más rápido** en un dispositivo y **94× más rápido** controlando ambos teléfonos a la vez (`4.18 s → 44.5 ms`).

La letra pequeña: `adb` paga el arranque de proceso en cada comando mientras `box-adb` mantiene una sesión caliente. Esa es la parte injusta — y exactamente lo que siente el usuario.

![Controversia y letra pequeña — El usuario sigue notando el lag.](../../pr-images/box-adb-pr-2-controversy_es.png)

## Comparativa de funciones

![Comparativa — adb vs scrcpy vs box-adb](../../pr-images/box-adb-pr-3-comparison_es.png)

| Función | adb | scrcpy | box-adb |
| :--- | :---: | :---: | :---: |
| Espejo de pantalla + ratón/teclado | No | Sí | Sí (`box-mirror`) |
| Árbol UI estructurado | Limitado (XML crudo) | No | Sí |
| Buscar y tocar por nodo UI | No | No | Sí |
| Eventos de teclado | Sí | Sí | Sí |
| Swipe / pulsación larga | Sí | Sí | Sí |
| Entrada Unicode y UTF-8 | Limitado | Sí (portapapeles) | Sí |
| Captura de pantalla | Sí | No | Sí |
| Gestión de apps | Sí | Limitado (instalar APK) | Sí |
| Transferencia bidireccional | Sí | Limitado (arrastrar APK) | Sí |
| Port forward / reverse | Sí | Vía adb | Sí |
| Logcat | Sí | No | Sí |
| Emparejamiento Wi-Fi | Sí | Vía adb | Sí |
| Alias de dispositivos | No | No | Sí |
| Control multi-dispositivo | Sí (serial) | Sí (serial) | Sí (alias o serial) |
| API para Agentes (MCP) | No | No | Sí |

## Estructura del proyecto

| Crate | Función |
| :--- | :--- |
| `box-adb` | Cliente ADB sobre el servidor ADB: shell, archivos, forward/reverse, logcat, Wi-Fi, apps, monitor, alias |
| `box-device-proto` | Protocolo de control compartido entre host y agente |
| `box-device-client` | Cliente host para el agente en el dispositivo |
| `box-ui-tree` | Modelo de jerarquía UI, selectores y parseo de volcados ADB |
| `box-device-agent` | Agente Android en el dispositivo (JNI, cdylib) |
| `box-device-cli` | CLI host para dispositivos, apps, archivos, texto e inspección UI |
| `box-mirror` | Espejo de pantalla con entrada, audio y decodificación macOS VideoToolbox |
| `box-device-mcp` | Servidor MCP que expone 30 herramientas a agentes IA |

## Inicio rápido

### Instalación en una línea (macOS, Linux y Windows)

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

<details>
<summary>Opciones del instalador (fijar versión, conservar alias originales, instalación offline, desinstalar)</summary>

```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --version v0.2.0 --no-aliases
sh install.sh --from-file ./box-adb-0.2.0-macos-universal.tar.gz
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --uninstall
```

</details>

### O deja que tu Agente IA lo instale

Copia y pega este prompt en Claude Code, OpenCode, Cursor, Codex o Antigravity:

```text
Install box-adb on my machine and wire up its MCP server:
1. Check my OS and run the official installer:
   - macOS / Linux: curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
   - Windows (PowerShell): irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
2. Verify installation with `box-adb --box-version` and list connected Android devices (`box-adb devices -l`).
3. Register `box-adb mcp` (stdio) in my active AI agent / MCP config if not already configured, and test it with `echo '{"jsonrpc":"2.0","id":1,"method":"initialize"}' | box-adb mcp`.
4. Report the installed version, connected devices (or remind me to enable USB Debugging if none are attached), and confirm MCP is ready.
```

### Comandos diarios

```sh
box-adb device devices
box-adb device alias set pixel5 08101FDD4000BP
box-adb device status pixel5
box-adb device apps
box-adb device launch com.instagram.barcelona pixel5
box-adb device type "Xin chào 👋" pixel5
box-adb device ls /sdcard/Download
box-adb device pull /sdcard/Download/photo.jpg
box-adb device install app.apk
box-adb device dump-ui pixel5
box-adb device find-text "Threads" pixel5
```

### Instalación manual desde archivo de lanzamiento

Descarga el archivo para tu sistema operativo desde [GitHub Releases](https://github.com/bizbox-asia/box-adb/releases).

```sh
./box-adb devices -l
./box-adb --box-version
./box-adb device status pixel5
./box-adb mcp
./box-adb mirror --serial pixel5
```

Para migrar sin fricción, añade `alias adb="box-adb"` y `alias scrcpy="box-adb mirror"`. Si `adb` oficial está fuera de `PATH`, define `BOX_ADB_ADB_PATH`. Los alias se guardan en `~/.config/box-adb/devices.conf`.

## Servidor MCP

El servidor MCP expone **30 herramientas**:

- **Dispositivos** (5): `box_device_list`, `box_device_status`, `box_device_pair`, `box_device_connect`, `box_device_disconnect`
- **UI** (7): `box_ui_snapshot`, `box_ui_find`, `box_ui_tap`, `box_key`, `box_text`, `box_swipe`, `box_long_press`
- **Pantalla** (2): `box_screenshot`, `box_screen`
- **Apps** (5): `box_device_apps`, `box_device_launch`, `box_device_force_stop`, `box_app_install`, `box_app_uninstall`
- **Archivos** (3): `box_fs_list`, `box_fs_pull`, `box_fs_push`
- **Shell y sistema** (5): `box_shell`, `box_shell_ro`, `box_intent`, `box_clipboard`, `box_logcat`
- **Puertos** (3): `box_reverse_list`, `box_reverse_add`, `box_reverse_remove`

```sh
box-adb mcp
```

## Uso con a2a

[a2a](https://a2a.bizbox.asia) convierte cada máquina con tus agentes en una sola malla.

```sh
curl -fsSL https://a2a.bizbox.asia/install.sh | sh
a2a init --name pixel5-mac --mode opencode --workspace .
a2a setup-mcp --target opencode
a2a serve --name pixel5-mac
```

Desde otra máquina:

```sh
a2a send pixel5-mac "snapshot the UI and tap the Like button"
```

Documentación: [a2a.bizbox.asia](https://a2a.bizbox.asia)

## Documentación

- [`CHANGELOG.md`](../CHANGELOG.md) — historial de versiones ([Tiếng Việt](../vi/CHANGELOG.vi.md))
- [`CLI_MATRIX.md`](../CLI_MATRIX.md) — matriz CLI `adb` | `scrcpy` | `box-adb` ([Tiếng Việt](../vi/CLI_MATRIX.vi.md))
- [`BENCHMARK.md`](../BENCHMARK.md) — cifras de benchmark ([Tiếng Việt](../vi/BENCHMARK.vi.md))

## Licencia

`box-adb` es copyright © Bizbox.asia. Atribuciones en [NOTICE](../../NOTICE).
