---
title: "Ridge Bank: localization"
description: How Ridge Bank speaks French and Arabic. Translation files keyed by the English text, plurals, money written the local way, right-to-left screens, and tests in each language.
---

# Localization

Ridge Bank is written in English, with translations in `locales/fr.json` and `locales/ar.json`. On a phone set to French, the screens are in French, amounts are written the French way, and plurals follow French rules. In Arabic the whole screen lays out from the right.

**Files:** [`locales/fr.json`](%GITHUB%/blob/main/examples/bank/locales/fr.json), [`locales/ar.json`](%GITHUB%/blob/main/examples/bank/locales/ar.json), and the tests in [`screens/home.kn`](%GITHUB%/blob/main/examples/bank/screens/home.kn) and [`screens/signin.kn`](%GITHUB%/blob/main/examples/bank/screens/signin.kn)

<div class="example-shots">
<figure class="example-shot"><img src="/examples/bank-fr-signin.webp" alt="The sign-in screen in French: Bon retour, Code PIN, Se connecter, Continuer avec Apple and Continuer avec Google." width="390" height="848" loading="lazy"><figcaption>Sign-in in French.</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-fr-home.webp" alt="Home in French: Accueil, Solde total, 15 740,55 GHS, 2 comptes, Envoyer, Crédit, Comptes, Devises, Dépenses, 1 035,50 GHS cette semaine, Semaine and Mois." width="390" height="848" loading="lazy"><figcaption>Home in French: <code>15 740,55 GHS</code>.</figcaption></figure>
<figure class="example-shot"><img src="/examples/bank-ar-home.webp" alt="Home in Arabic, laid out from the right, with the balance card, shortcuts and tab bar mirrored. Some labels without a translation yet are in English." width="390" height="848" loading="lazy"><figcaption>Home in Arabic, from the right. Untranslated text stays English.</figcaption></figure>
</div>

## See it in another language

In the preview, switch the running app's language from a second terminal with [`kente drive`](/docs/drive). Here the preview runs on port 7710:

```sh
kente dev --web examples/bank/bank.kn --port 7710
```

```sh
kente drive --port 7710 locale fr
```

```text
now in fr
```

`kente drive --port 7710 locale ar-GH` switches to Arabic. Those are the commands behind the screenshots above.

## Translations are keyed by the English text

There's nothing to mark in the code. Every piece of text in a view is looked up in the language's file, by the text as written in the source:

<<< @/snippets/examples/bank-l10n/fr-signin.json

Text with `{...}` keeps the same placeholders in the translation, as in `"Welcome back, {app.customer}": "Bon retour, {app.customer}"`. An empty translation means "not translated yet", and the English shows. The Arabic file still has many, such as:

<<< @/snippets/examples/bank-l10n/ar-empty.json

That's why some labels on the Arabic screenshot are in English.

## Plurals

In the code, `plural(...)` gives the English forms:

<<< @/snippets/examples/bank-l10n/plural.kn

Each language's file gives the forms that language has. French has two:

<<< @/snippets/examples/bank-l10n/fr-plural.json

Arabic has six, including a separate form for exactly two ("حسابان"):

<<< @/snippets/examples/bank-l10n/ar-plural.json

## Money and numbers

`cedis(amount)` in `model.kn` is `GHS(amount).format()`, and `format()` follows the language with no extra code: `GHS 15,740.55` in English, `15 740,55 GHS` in French. See [Localization](/docs/localization).

## Keeping the files up to date

`kente i18n extract` finds every piece of text in the app and adds the new ones to each language file, with empty translations. Run in a copy of the bank folder, it shows that the files have fallen behind the app's latest screens:

```sh
kente i18n extract bank/bank.kn --locale fr
```

```text
bank/locales/ar.json: 201 strings, 63 new, 182 to translate, 2 no longer shown (kept at the end: delete them when you're sure)
bank/locales/fr.json: 201 strings, 63 new, 163 to translate, 2 no longer shown (kept at the end: delete them when you're sure)
```

Editing English text changes its key, so after you change a label, run it again and move the translation across. See [Write the files with kente i18n extract](/docs/localization#write-the-files-with-kente-i18n-extract).

## The tests

<<< @/snippets/examples/bank-l10n/test-home.kn

`launch(Main(), locale: "fr")` starts the app in French. The test checks a word, a plural, money and a sum written the French way, types into a field by its French name ("Période") and taps a French button. `rightToLeft()` says whether the screen is laid out from the right.

<<< @/snippets/examples/bank-l10n/test-signin.kn

These run with the rest of each file's tests: `kente test examples/bank/screens/home.kn` and `kente test examples/bank/screens/signin.kn`.

## Kente features it uses

| Feature | Here | Read more |
| --- | --- | --- |
| `locales/*.json` keyed by text | French and Arabic | [Localization](/docs/localization) |
| `plural(...)` | Account count | [Localization](/docs/localization) |
| Money per language | Balances | [Time and money](/docs/time-money) |
| Right-to-left layout | Arabic | [Localization](/docs/localization) |
| `kente i18n extract` | Updating the files | [Localization](/docs/localization#write-the-files-with-kente-i18n-extract) |
| `launch(..., locale:)`, `rightToLeft()` | Tests | [Tests](/docs/tests#languages) |
| `kente drive locale` | The preview | [Driving an app](/docs/drive) |

## Things to try

1. **Translate a label.** Give `"Recent activity"` a French translation in `fr.json`, then `kente drive --port 7710 locale fr` in the preview.
2. **Change an English label.** Change `"Total balance"` to `"Your balance"` in `home.kn` and run `kente test examples/bank/screens/home.kn`. Three tests fail: the English one looks for the old words, and the French and Arabic ones fail because their translations sit under the old key:

   ```text
       ✗ Home in French: its words, a plural and money as the French write it
         "Solde total" didn't show within 5 s
       ✗ Home in Arabic reads from the right
         "الرصيد الإجمالي" didn't show within 5 s
       ✗ English reads from the left
         "Total balance" didn't show within 5 s
   ✗ 3 failed, 5 passed
   ```
3. **Add a language.** Run `kente i18n extract` with another `--locale` in a copy of the folder and look at the file it starts.

## Full source

The language files are long lists of pairs. Read them on GitHub: [`fr.json`](%GITHUB%/blob/main/examples/bank/locales/fr.json), [`ar.json`](%GITHUB%/blob/main/examples/bank/locales/ar.json).
