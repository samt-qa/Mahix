<div align="center">

<img src="assets/icon/icon.svg" width="96" height="96" alt="أيقونة Zalix">

# Zalix

**يزيل برامج ويندوز، ويجد ما تركته خلفها ويشرح السبب، وكل تنظيف يمكن التراجع عنه.**

[![CI](https://github.com/samt-qa/Zalix/actions/workflows/ci.yml/badge.svg)](https://github.com/samt-qa/Zalix/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-8A1538.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-B8963E.svg)](https://www.rust-lang.org)
[![Platform: Windows](https://img.shields.io/badge/platform-Windows%20x64-informational.svg)](#البناء)

[English](README.md) · **العربية**

</div>

<div dir="rtl">

> [!WARNING]
> ‏Zalix في مرحلته الأولى: أداة سطر أوامر. تُختبر دورتها الكاملة على ويندوز ببرنامج وهمي مع كل تغيير، **ولم تُجرَّب بعد مع برامج حقيقية كثيرة**. جرّبها في جهاز افتراضي أولاً.

## ما يفعله

- **يزيل البرامج** بمزيلاتها الأصلية، وبصمت لما يدعم ذلك.
- **يجد البقايا** في مجلدات البرامج والبيانات، وفي عرضَي الريجستري (32 و64 بت).
- **يشرح كل نتيجة** بدرجة ثقة وأسبابها.
- **يتراجع عن التنظيف:** تُنقل الملفات والمفاتيح معاً إلى الحجر، وتعود بأمر واحد.
- **يبيّن ما أضافه المثبّت** بمقارنة النظام قبل التثبيت وبعده.
- **صغير:** ملف واحد بلا متطلبات، ولا يحوي أي كود للاتصال بالشبكة.

## الأوامر

| الأمر | الوظيفة | يغيّر النظام؟ |
|---|---|---|
| `zalix list [كلمة]` | عرض البرامج المثبتة | لا |
| `zalix leftovers <برنامج>` | عرض البقايا مع الدرجة والأسباب | لا |
| `zalix uninstall <برنامج>` | تشغيل مزيل البرنامج الأصلي | نعم |
| `zalix clean <برنامج>` | معاينة التنظيف | لا |
| `zalix clean <برنامج> --yes` | نقل البقايا إلى الحجر | نعم، مع إمكانية التراجع |
| `zalix history` | جلسات التنظيف السابقة | لا |
| `zalix restore <جلسة>` | إرجاع كل ما نُقل | نعم |
| `zalix snapshot <ملف>` | لقطة للنظام | لا |
| `zalix diff <قبل> <بعد>` | ما أضافه برنامج أثناء تثبيته | لا |

البرامج المثبتة لجميع المستخدمين تحتاج نافذة أوامر مفتوحة كمسؤول.

## البناء

لا يوجد إصدار للتنزيل بعد. على ويندوز 64 بت مع [Rust](https://rustup.rs):

```sh
cargo build --release
```

الناتج في `target/release/zalix.exe`. وللبناء من لينكس راجع [CONTRIBUTING.md](CONTRIBUTING.md).

## الوثائق

- [الخطة والتصميم والمقارنة](docs/DESIGN.md)
- [قواعد الأمان والحدود المعروفة](docs/SAFETY.md)

## الرخصة

‏Zalix من [سمت للحلول البرمجية](https://samt.qa)، برخصة [MIT](LICENSE). ولا علاقة له بـ IObit أو Bulk Crap Uninstaller.

</div>
