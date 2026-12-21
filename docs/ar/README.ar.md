# box-adb

**أداة ADB مُعاد كتابتها بلغة Rust. أسرع حتى 823×.**

> نعم، المقارنة غير عادلة. تماماً مثل انتظار 2.4 ثانية للحصول على شجرة الواجهة UI.

`Rust · edition 2024` · `macOS · Linux · Windows + Android` · `8 crates` · `30 MCP tools` · `2 devices` · `128 tests` · `823× كحد أقصى`

[English](../../README.md) · [Tiếng Việt](../vi/README.vi.md) · [简体中文](../zh-CN/README.zh-CN.md) · [繁體中文 (香港)](../zh-HK/README.zh-HK.md) · [日本語](../ja/README.ja.md) · [한국어](../ko/README.ko.md) · [Español](../es/README.es.md) · [Português](../pt-BR/README.pt-BR.md) · [Bahasa Indonesia](../id/README.id.md) · [Français](../fr/README.fr.md) · [Deutsch](../de/README.de.md) · [Русский](../ru/README.ru.md) · [हिन्दी](../hi/README.hi.md) · [ภาษาไทย](../th/README.th.md) · **العربية** · [Changelog](../CHANGELOG.md)

![box-adb — أعدنا كتابة ADB بلغة Rust. أسرع حتى 823×.](../../pr-images/box-adb-pr-1-benchmark_ar.png)

## ما هي أداة box-adb؟

`box-adb` هو عميل ADB ومجموعة أدوات أتمتة أجهزة مكتوبة بالكامل بلغة Rust. تتحدث الأداة ببروتوكول ADB القياسي عبر خادم ADB العامل على جهازك (`127.0.0.1:5037`) دون استبدال الخدمة الخلفية، وتتوفر بأربعة أشكال: مكتبة Rust، واجهة سطر أوامر CLI، خادم MCP لوكلاء الذكاء الاصطناعي (30 أداة)، وعكس الشاشة (`box-mirror`).

## أبرز المزايا

- **نواة واحدة، ثلاث واجهات** — المكتبة و CLI وخادم MCP تشترك في السلوك نفسه تماماً.
- **أسماء مستعارة للأجهزة** — استخدم `pixel5` / `zfold3` بدلاً من الأرقام التسلسلية الطويلة.
- **واجهة UI مهيكلة** — التقط شجرة الواجهة وابحث عن العنصر وانقر عليه دون تخمين الإحداثيات.
- **إدخال UTF-8 مباشر** — النصوص العربية والفيتنامية والإيموجي تدخل مباشرة دون تشويه لوحة المفاتيح.
- **لقطات شاشة فائقة السرعة** — 1.51 ms من الذاكرة المخبأة (14.97–67.78 ms حية) لدقة 720p.

## اختبارات الأداء

تم القياس حياً عبر USB على **Galaxy Z Fold 3 (Android 15)** و **Pixel 5 (Android 14)** بتاريخ 2026-12-21. الجداول الكاملة: [`BENCHMARK.md`](../BENCHMARK.md) · [`BENCHMARK.vi.md`](../vi/BENCHMARK.vi.md).

| المهمة | adb / scrcpy 5.1 | box-adb v0.2.0 | التسريع |
| :--- | ---: | ---: | ---: |
| لقطة شاشة 720p (Z Fold 3) | 1,243.35 ms | **1.51 ms** | **823.4×** |
| لقطة شجرة UI (Z Fold 3) | 2,418.38 ms | **3.82 ms** | **633.1×** |
| إعادة اتصال الجلسة (Pixel 5) | 783.75 ms *(scrcpy 5.1)* | **2.05 ms** | **382.3×** |
| اللمس وإدخال المفاتيح (Z Fold 3) | 173.45 ms | **1.17 ms** | **148.2×** |
| هاتفان بالتوازي: لقطة شاشة | 1,187.30 ms | **10.53 ms** | **112.8×** |
| هاتفان بالتوازي: مسار 10 خطوات | 4,179.16 ms | **44.48 ms** | **94.0×** |

![الجدل والتفاصيل — المستخدم لا يشعر إلا بالبطء.](../../pr-images/box-adb-pr-2-controversy_ar.png)

## مقارنة الميزات

![مقارنة الميزات — adb مقابل scrcpy مقابل box-adb](../../pr-images/box-adb-pr-3-comparison_ar.png)

## البدء السريع

**macOS & Linux:**
```sh
curl -fsSL https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
```

## الوثائق والترخيص

- [`CHANGELOG.md`](../CHANGELOG.md) · [`CLI_MATRIX.md`](../CLI_MATRIX.md) · [`BENCHMARK.md`](../BENCHMARK.md) · [NOTICE](../../NOTICE)

حقوق النشر © Bizbox.asia.
