# box-adb

**ADB को Rust में फिर से लिखा गया। 823× तक तेज़।**

> हाँ, बेंचमार्क "अन्यायपूर्ण" है। बिल्कुल वैसे ही जैसे UI डंप के लिए 2.4 सेकंड इंतज़ार करना।

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× अधिकतम`

[English](../../README.md) · [Tiếng Việt](../vi/README.vi.md) · [简体中文](../zh-CN/README.zh-CN.md) · [繁體中文 (香港)](../zh-HK/README.zh-HK.md) · [日本語](../ja/README.ja.md) · [한국어](../ko/README.ko.md) · [Español](../es/README.es.md) · [Português](../pt-BR/README.pt-BR.md) · [Bahasa Indonesia](../id/README.id.md) · [Français](../fr/README.fr.md) · [Deutsch](../de/README.de.md) · [Русский](../ru/README.ru.md) · **हिन्दी** · [ภาษาไทย](../th/README.th.md) · [العربية](../ar/README.ar.md) · [Changelog](../CHANGELOG.md)

![box-adb — हमने ADB को Rust में फिर से लिखा। 823× तक तेज़।](../../pr-images/box-adb-pr-1-benchmark_hi.png)

## box-adb क्या है?

`box-adb` एक शुद्ध Rust ADB क्लाइंट और डिवाइस ऑटोमेशन टूलकिट है। यह आपकी मशीन पर पहले से चल रहे ADB सर्वर (`127.0.0.1:5037`) के ज़रिए मानक ADB प्रोटोकॉल से बात करता है और चार रूपों में आता है: Rust लाइब्रेरी, CLI, AI एजेंट्स के लिए MCP सर्वर (30 टूल्स), और स्क्रीन मिरर (`box-mirror`)।

## मुख्य विशेषताएँ

- **एक कोर, तीन फ्रंट-एंड** — लाइब्रेरी, CLI और MCP सर्वर एक जैसा व्यवहार साझा करते हैं।
- **डिवाइस उपनाम** — लंबे सीरियल की जगह `pixel5` / `zfold3` का उपयोग करें।
- **स्ट्रक्चर्ड UI** — UI ट्री का स्नैपशॉट लें, नोड खोजें और बिना कोऑर्डिनेट अनुमान लगाए टैप/स्वाइप करें।
- **सीधा UTF-8 टेक्स्ट इनपुट** — इमोजी और बहुभाषी टेक्स्ट बिना कीबोर्ड गड़बड़ी के सीधे इनपुट होता है।
- **तेज़ स्क्रीनशॉट** — 720p फ़्रेम के लिए कैश्ड 1.51 ms (लाइव 14.97–67.78 ms)।

## बेंचमार्क

2026-12-21 को **Galaxy Z Fold 3 (Android 15)** और **Pixel 5 (Android 14)** पर USB के ज़रिए लाइव मापा गया। पूरी तालिकाएँ: [`BENCHMARK.md`](../BENCHMARK.md) · [`BENCHMARK.vi.md`](../vi/BENCHMARK.vi.md).

| कार्य | adb / scrcpy 5.1 | box-adb v0.2.0 | स्पीडअप |
| :--- | ---: | ---: | ---: |
| 720p स्क्रीनशॉट (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| UI ट्री स्नैपशॉट (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| सेशन रीकनेक्ट (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| टैप और की इनपुट (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| 2 फ़ोन समानांतर: स्क्रीनशॉट | 1,187.30 ms | **10.53 ms** | **112.8×** |
| 2 फ़ोन समानांतर: 10-स्टेप फ़्लो | 4,179.16 ms | **44.48 ms** | **94.0×** |

![विवाद और बारीकियाँ — यूज़र को सिर्फ़ लैग दिखता है।](../../pr-images/box-adb-pr-2-controversy_hi.png)

## फ़ीचर तुलना

![फ़ीचर तुलना — adb vs scrcpy vs box-adb](../../pr-images/box-adb-pr-3-comparison_hi.png)

## त्वरित शुरुआत

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

## दस्तावेज़ और लाइसेंस

- [`CHANGELOG.md`](../CHANGELOG.md) · [`CLI_MATRIX.md`](../CLI_MATRIX.md) · [`BENCHMARK.md`](../BENCHMARK.md) · [NOTICE](../../NOTICE)

`box-adb` कॉपीराइट © Bizbox.asia.
