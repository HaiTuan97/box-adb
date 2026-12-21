# box-adb

**Rust로 재작성한 ADB. 최대 823× 더 빠르게.**

> 맞습니다, 이 벤치마크는 불공정합니다. UI 덤프를 2.4초씩 기다리는 것도 마찬가지죠.

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× best case`

[English](../../README.md) · [Tiếng Việt](../vi/README.vi.md) · [简体中文](../zh-CN/README.zh-CN.md) · [繁體中文 (香港)](../zh-HK/README.zh-HK.md) · [日本語](../ja/README.ja.md) · **한국어** · [Español](../es/README.es.md) · [Português](../pt-BR/README.pt-BR.md) · [Bahasa Indonesia](../id/README.id.md) · [Français](../fr/README.fr.md) · [Deutsch](../de/README.de.md) · [Русский](../ru/README.ru.md) · [हिन्दी](../hi/README.hi.md) · [ภาษาไทย](../th/README.th.md) · [العربية](../ar/README.ar.md) · [Changelog](../CHANGELOG.md)

![box-adb — ADB를 Rust로 재작성했습니다. 최대 823× 더 빠르게.](../../pr-images/box-adb-pr-1-benchmark_ko.png)

## box-adb란?

`box-adb`는 순수 Rust로 구현된 ADB 클라이언트 및 디바이스 자동화 툴킷입니다. 머신에서 이미 실행 중인 ADB 서버(`127.0.0.1:5037`)를 통해 표준 ADB 프로토콜로 통신하며(기존 데몬을 대체하지 않음), Rust 라이브러리, 호스트 CLI, AI 에이전트용 MCP 서버, 화면 미러링의 4가지 형태로 제공됩니다.

Mac에서 실제 Android 스마트폰(Pixel 5 `redfin` Android 14 / Galaxy Z Fold 3 `q2q` Android 15)을 제어하는 팀을 위해 설계되었습니다.

## 주요 특징

- **하나의 코어, 세 가지 프런트엔드** — 라이브러리, CLI, MCP 서버가 동일한 동작을 공유하여 명령어 파편화를 방지합니다.
- **디바이스 별칭** — 긴 시리얼 번호 대신 `pixel5` / `zfold3`를 사용할 수 있으며, 멀티 디바이스 환경에서는 시리얼 번호도 그대로 동작합니다.
- **구조화된 UI** — UI 트리를 스냅샷하고 노드를 검색해 좌표 추측 없이 해당 노드를 탭 / 스와이프 / 길게 누를 수 있습니다.
- **직접 텍스트 입력** — 성조가 있는 베트남어, 이모지, 다국어 혼합 텍스트도 키보드 깨짐 없이 UTF-8로 직접 입력합니다.
- **초고속 스크린샷** — 720p 프레임 기준 캐시 1.51 ms(실시간 14.97–67.78 ms).
- **양방향 파일 전송** — push, pull 및 디렉터리 목록 조회.
- **앱 관리** — 설치, 제거, 실행, 강제 종료.
- **깔끔한 ADB 세션** — 세션 종료 시 forward / reverse 포트 포워딩을 자동 정리합니다.
- **Logcat 및 Wi-Fi 페어링** — CLI와 MCP 서버에서 바로 지원.
- **화면 미러링** — `box-mirror`를 통한 입력 지원 화면 미러링.
- **디바이스 워처** — 스마트폰 연결/해제 시 디바이스 목록을 자동 갱신합니다.

## 벤치마크

2026-12-21 **Galaxy Z Fold 3 (Android 15)** 및 **Pixel 5 (Android 14)**에서 USB로 실시간 측정. 낮을수록 좋습니다. 전체 단일/듀얼 디바이스 표: [`BENCHMARK.md`](../BENCHMARK.md) · [`BENCHMARK.vi.md`](../vi/BENCHMARK.vi.md).

| 작업 | adb / scrcpy 5.1 | box-adb v0.2.0 | 속도 향상 |
| :--- | ---: | ---: | ---: |
| 720p 스크린샷 (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| UI 트리 스냅샷 (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| 세션 재연결 (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| 탭 및 키 입력 (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 2대 병렬: 스크린샷 | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 2대 병렬: 10단계 전체 워크플로우 | 4,179.16 ms | **44.48 ms** | **94.0×** |

단일 기기 작업 **최대 823× 더 빠르게**, 2대 동시 제어 **94× 더 빠르게** (`4.18 s → 44.5 ms`).

참고: `adb`는 매 명령마다 프로세스 시작 비용을 지불하는 반면 `box-adb`는 웜 세션을 유지합니다. 바로 그 점이 '불공정한' 부분이자 사용자가 실제로 체감하는 차이입니다.

![논쟁과 세부 사항 — 하지만 사용자는 랙만 느낍니다.](../../pr-images/box-adb-pr-2-controversy_ko.png)

## 기능 비교

![기능 비교 — adb vs scrcpy vs box-adb](../../pr-images/box-adb-pr-3-comparison_ko.png)

| 기능 | adb | scrcpy | box-adb |
| :--- | :---: | :---: | :---: |
| 화면 미러링 + 마우스/키보드 | 미지원 | 지원 | 지원 (`box-mirror`) |
| 구조화된 UI 트리 | 제한적 (원본 XML) | 미지원 | 지원 |
| UI 노드로 찾기 및 탭 | 미지원 | 미지원 | 지원 |
| 키 이벤트 | 지원 | 지원 | 지원 |
| 스와이프 / 길게 누르기 | 지원 | 지원 | 지원 |
| Unicode 및 다국어 텍스트 입력 | 제한적 | 지원 (클립보드) | 지원 |
| 스크린샷 | 지원 | 미지원 | 지원 |
| 앱 관리 (설치 / 제거 / 실행 / 중지) | 지원 | 제한적 (APK 설치) | 지원 |
| 양방향 파일 전송 | 지원 | 제한적 (APK 드래그) | 지원 |
| 포트 포워드 / 리버스 | 지원 | adb 경유 | 지원 |
| Logcat | 지원 | 미지원 | 지원 |
| Wi-Fi 페어링 | 지원 | adb 경유 | 지원 |
| 디바이스 별칭 | 미지원 | 미지원 | 지원 |
| 멀티 디바이스 제어 | 지원 (시리얼) | 지원 (시리얼) | 지원 (별칭 또는 시리얼) |
| Agent API (MCP) | 미지원 | 미지원 | 지원 |

## 프로젝트 구조

| Crate | 역할 |
| :--- | :--- |
| `box-adb` | ADB 서버 기반 ADB 클라이언트: shell, 파일 동기화, forward/reverse, logcat, 무선 페어링, 앱 설치, 디바이스 워처, 별칭 |
| `box-device-proto` | 호스트와 디바이스 에이전트 간 공유 제어 프로토콜 |
| `box-device-client` | 디바이스 에이전트용 호스트 클라이언트 |
| `box-ui-tree` | UI 계층 모델, 셀렉터 및 ADB UI 덤프 파싱 |
| `box-device-agent` | Android 디바이스 에이전트 (JNI, cdylib) |
| `box-device-cli` | 디바이스, 앱, 파일, 텍스트 입력 및 UI 검사용 호스트 CLI |
| `box-mirror` | 입력, 오디오 및 macOS VideoToolbox 디코딩 지원 화면 미러링 |
| `box-device-mcp` | AI 에이전트에 30개 도구를 제공하는 MCP 서버 |

## 빠른 시작

### 한 줄 설치 (macOS, Linux & Windows)

최신 릴리스를 자동 다운로드하고 SHA-256 검증 후 `box-adb` + `box-mirror`를 설치하며, 셸 설정(`PATH`, 데몬 가속, `adb`/`scrcpy` 별칭)과 데몬 실행까지 완료합니다:

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

<details>
<summary>설치 옵션 (버전 고정, 기존 adb/scrcpy 별칭 유지, 오프라인 아카이브, 제거)</summary>

```sh
# 버전 고정 또는 adb/scrcpy 별칭 추가 건너뛰기
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --version v0.2.0 --no-aliases

# 다운로드한 릴리스 아카이브에서 오프라인 설치
sh install.sh --from-file ./box-adb-0.2.0-macos-universal.tar.gz

# 깔끔하게 제거
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh -s -- --uninstall
```

</details>

### 또는 AI 에이전트에게 설치 맡기기

Claude Code, OpenCode, Cursor, Codex, Antigravity에 아래 프롬프트를 복사해 붙여넣으세요:

```text
Install box-adb on my machine and wire up its MCP server:
1. Check my OS and run the official installer:
   - macOS / Linux: curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
   - Windows (PowerShell): irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
2. Verify installation with `box-adb --box-version` and list connected Android devices (`box-adb devices -l`).
3. Register `box-adb mcp` (stdio) in my active AI agent / MCP config if not already configured, and test it with `echo '{"jsonrpc":"2.0","id":1,"method":"initialize"}' | box-adb mcp`.
4. Report the installed version, connected devices (or remind me to enable USB Debugging if none are attached), and confirm MCP is ready.
```

### 일상 명령어

설치 후(Android 폰에서 USB 디버깅 활성화 필요):

```sh
# 디바이스 및 별칭
box-adb device devices
box-adb device alias set pixel5 08101FDD4000BP
box-adb device status pixel5

# 앱 및 입력
box-adb device apps
box-adb device launch com.instagram.barcelona pixel5
box-adb device type "Xin chào 👋" pixel5

# 파일 및 UI
box-adb device ls /sdcard/Download
box-adb device pull /sdcard/Download/photo.jpg
box-adb device install app.apk
box-adb device dump-ui pixel5
box-adb device find-text "Threads" pixel5
```

### 릴리스 아카이브에서 수동 설치

[GitHub Releases](https://github.com/bizbox-asia/box-adb/releases)에서 OS에 맞는 아카이브를 다운로드하세요. 각 아카이브에는 Android ARM64 에이전트가 내장된 `box-adb`(Windows는 `box-adb.exe`, macOS는 `box-mirror` 포함)가 들어 있습니다. 라이선스 파일과 함께 압축을 해제하세요. ADB 서버는 Platform Tools가 제공합니다.

```sh
./box-adb devices -l
./box-adb --box-version
./box-adb device status pixel5
./box-adb mcp
./box-adb mirror --serial pixel5
```

Windows에서는 `box-adb.exe`를 사용합니다. 화면 미러링은 macOS (VideoToolbox), Windows, Linux (정적 OpenH264)에서 동작합니다. ADB 명령은 Platform Tools 문법, 출력, 종료 코드를 유지하며 `-s <alias>` / `ANDROID_SERIAL=<alias>`는 저장된 별칭을 자동 해석합니다. 원활한 전환을 위해 `alias adb="box-adb"` 및 `alias scrcpy="box-adb mirror"`를 추가하세요(또는 `adb`/`scrcpy` 심볼릭 링크). 공식 `adb`가 `PATH` 외부에 있으면 `BOX_ADB_ADB_PATH`를 설정하세요. 기존 별칭은 `~/.config/box-adb/devices.conf`에 유지됩니다.

구형 Box 에이전트가 실행 중인 기기를 업그레이드할 때는 기존 미러 창을 닫고 `box-adb device upgrade-agent SERIAL_OR_ALIAS`를 실행하면 선택한 기기의 Android UI 자동화 세션이 안전하게 인계됩니다.

## MCP 서버

MCP 서버는 **30개 도구**를 제공합니다:

- **디바이스** (5): `box_device_list`, `box_device_status`, `box_device_pair`, `box_device_connect`, `box_device_disconnect`
- **UI** (7): `box_ui_snapshot`, `box_ui_find`, `box_ui_tap`, `box_key`, `box_text`, `box_swipe`, `box_long_press`
- **화면** (2): `box_screenshot`, `box_screen`
- **앱** (5): `box_device_apps`, `box_device_launch`, `box_device_force_stop`, `box_app_install`, `box_app_uninstall`
- **파일** (3): `box_fs_list`, `box_fs_pull`, `box_fs_push`
- **Shell 및 시스템** (5): `box_shell`, `box_shell_ro`, `box_intent`, `box_clipboard`, `box_logcat`
- **포트** (3): `box_reverse_list`, `box_reverse_add`, `box_reverse_remove`

```sh
# stdio로 MCP 서버 시작
box-adb mcp
```

## a2a와 함께 사용하기

[a2a](https://a2a.bizbox.asia)는 에이전트를 실행하는 모든 머신을 하나의 메시로 연결합니다. `box-device-mcp`가 실행되는 Mac에 폰을 연결하고 메시로 묶으면, 다른 노드의 에이전트도 `box_*` 도구를 통해 기기를 제어할 수 있습니다.

```sh
curl -fsSL https://a2a.bizbox.asia/install.sh | sh
a2a init --name pixel5-mac --mode opencode --workspace .
a2a setup-mcp --target opencode
a2a serve --name pixel5-mac
```

다른 머신에서 실행:

```sh
a2a send pixel5-mac "snapshot the UI and tap the Like button"
```

문서: [a2a.bizbox.asia](https://a2a.bizbox.asia)

## 문서

- [`CHANGELOG.md`](../CHANGELOG.md) — 릴리스 기록 ([Tiếng Việt](../vi/CHANGELOG.vi.md))
- [`CLI_MATRIX.md`](../CLI_MATRIX.md) — `adb` | `scrcpy` | `box-adb` CLI 매트릭스, OS 지원 및 마이그레이션 가이드 ([Tiếng Việt](../vi/CLI_MATRIX.vi.md))
- [`BENCHMARK.md`](../BENCHMARK.md) — 이중 언어 벤치마크 수치 ([Tiếng Việt](../vi/BENCHMARK.vi.md))

## 라이선스

`box-adb` 자체의 저작권은 © Bizbox.asia에 있습니다.

릴리스는 호스트에 설치된 Android SDK Platform Tools를 사용합니다. 별도로 제공되는 해당 배포판에는 AOSP ADB 및 libusb 라이선스가 적용됩니다. 구성 요소 저작권 표기는 [NOTICE](../../NOTICE)에 기록되어 있습니다.
