---
title: "Localization"
description: "Translations keyed by the text as written, plurals, numbers and money per language, and right-to-left screens."
lastUpdated: 1796688000000
prev: {"text":"Accessibility","link":"/docs/accessibility"}
next: {"text":"HTTP and JSON","link":"/docs/http-json"}
---

# Localization

Text written in a view is already translatable. There is no syntax to add: put a `locales/<code>.json` file in the app's [project folder](/docs/glossary#project-folder), keyed by the text as you wrote it, and the app shows it in the phone's language (ADR-024).

This whole program greets the person, counts their accounts and shows an amount, in English, French or Arabic:

<<< @/snippets/standalone/greeting/greeting.twl

Its French translation, `locales/fr.json` beside `greeting.twl`:

<<< @/snippets/standalone/greeting/locales/fr.json

## What gets translated

The words of the built-in views are looked up in the translation for the app's language: `Text`, a `Button`'s label, a `Screen`'s title, a field's placeholder and `error:`, a `Banner`'s message, a `Progress`'s `label:`, a [widget](/docs/widgets)'s `title:` and `description:`, `says:`, `hint:` and `toast`. The key is the text as written, holes and all: `Text("Welcome back, {name}")` is the key `Welcome back, {name}`.

- A translation may move the holes, naming them as the key does: `"Bon retour, {name}"`.
- Text with no translation, or an empty one, shows as written. An app with no `locales` folder pays nothing.
- Text that reaches a view from elsewhere (a `state`, a component's argument, a function's result) is looked up as it is when shown. With holes, it's matched to the template it fits, such as `"{cedis(values.sum { it })} this week"` in Ridge Bank's Home tab.
- Two places that show the same words share one translation. Text that must read differently in two places needs different words in the source.
- Editing the English text changes its key. Run `twila i18n extract` again and move the translation across.

## Plurals

`plural(n, one:, other:, zero:)` picks the words for a count. `zero:` is optional and is for none. Ridge Bank's Home tab:

<<< @/snippets/bank-plural.twl

The key is the `other:` text. A translation gives an object with the forms its language has, using the CLDR names `zero`, `one`, `two`, `few`, `many` and `other`. French has two:

```json
"{app.accounts.count} accounts": {"one": "{app.accounts.count} compte", "other": "{app.accounts.count} comptes"}
```

Arabic has six, so the sample's `locales/ar.json` gives all of them:

<<< @/snippets/standalone/greeting/locales/ar.json

## Write the files with `twila i18n extract`

```sh
twila i18n extract greeting.twl --locale fr
```

It writes every string the views show into `locales/fr.json` in the project folder, starting the file if there isn't one. Run it again after changing the app: it keeps what's translated, adds new strings empty, and updates every other file in `locales` too. Strings no longer shown stay at the end for you to delete. A plural gets one empty form per category the language has.

```text
locales/fr.json: 4 strings, 4 new, 4 to translate
```

The files are built into the program, so dev mode, hot reload, tests and release builds all see the same translations. The best file for the phone wins: `fr-CA.json`, else `fr.json`, else any `fr-*.json`.

## Numbers, money and dates

`x.format()`, `money.format()`, `date.format()` and a `Duration`'s `format()` write a value as the app's language does:

| Value | English | French |
| --- | --- | --- |
| `x.format(decimals: 2)`, with `x` 1175.5 | 1,175.50 | 1 175,50 |
| `money.GHS(1295.5).format()` | GHS 1,295.50 | 1 295,50 GHS |
| A date's `format()` | 8 Dec 2026 | 8 déc. 2026 |
| `date.format(.long)` | Tuesday, 8 December 2026 | mardi 8 décembre 2026 |
| `date.format(.time)` | 2:30 PM | 14:30 |
| `date.format(.relative)` | 5 min ago, yesterday, in 3 days | il y a 5 min, hier, dans 3 jours |
| `time.days(2.0).format()` | 2 days | 2 jours |
| `time.hours(26.0).format()` | 1 day 2 h | 1 jour 2 h |

`"{x}"` writes a value the same way in every language, for code to read: build text for a server or a file with holes, and text for people with `format()`. Digits are Latin in every language. Every date style is in [Time and money](/docs/time-money#write-a-date-for-people). Durations have their units in French, Spanish, Portuguese, German, Italian, Dutch, Swahili and Arabic ("siku 2" in Swahili, "1 Std. 5 Min." in German), and English in other languages.

## Language and region

`device.locale()`, after `use device`, gives the language the app shows:

| Field | Example |
| --- | --- |
| `code` | `"fr-FR"`, `"ar"`, `"en-GH"`: as the phone gives it |
| `language` | `"fr"` |
| `rightToLeft` | `true` for Arabic, Hebrew, Persian and Urdu |

The app follows the phone's language and changes with it: views that ask draw again. On iOS it comes from the preferred languages, on Android from the configuration, and in `twila dev --web` from the browser.

## Right to left

In Arabic, Hebrew, Persian and Urdu the screen lays out from the right. Rows run the other way, `leading` is on the right, bars and chevrons turn round, and back is a swipe from the right edge. You don't change the layout yourself: write it once, left to right, and it mirrors.

## Test it

`launch(Main(), locale: "fr")` starts the app in a language; without `locale:` it is English. `rightToLeft()` says whether the screen runs from the right. Ridge Bank checks Home in French and Arabic:

<<< @/snippets/bank-locale-test.twl

Tests tap and type by what shows, so in French they use the French words:

<<< @/snippets/bank-signin-fr-test.twl

## Try it in a running app

```sh
twila drive locale ar
twila drive locale
```

`twila drive locale ar` shows a [driven app](/docs/drive) in another language, as if the phone's had changed; with no code it prints the current one, with `(right to left)` when it is. To see translations on screen, run `twila dev --web` with the browser's language set, or change the phone's language.

## What it doesn't do

Translations are built in, without ICU: plural rules cover the common languages' whole numbers, numbers use Latin digits everywhere, and dates come in the [styles `DateStyle` names](/docs/time-money#write-a-date-for-people) rather than any pattern. Check a right-to-left screen on a phone before you ship, especially custom components and native views.

**Next:** load data from a server in [HTTP and JSON](/docs/http-json).
