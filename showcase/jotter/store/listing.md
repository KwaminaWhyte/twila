# Jotter: Google Play listing

Everything the Play Console asks for, ready to paste. Status: ready to upload, not on the store yet.

## Store listing

**App name** (30 max, 21 used)

```
Jotter: Offline Notes
```

**Short description** (80 max, 69 used)

```
Quick notes that stay on your phone. No account, no ads, no tracking.
```

**Full description** (4000 max)

```
Jotter is a quick, quiet notes app that keeps everything on your phone.

Write a note and it saves as you type. There's no account to make, no sign-in, no sync to set up and no connection needed. Jotter works the same on a plane, underground or with your data off, because it never goes online at all.

What you can do
- Write notes with a title and as much text as you like
- Pin the ones you need often, so they stay on top
- Search every note by any word in it
- Swipe a note to pin or delete it, and undo a delete you didn't mean
- Share a note to any app, or export every note at once as plain text
- Light and dark mode that follow your phone

Private by design
Your notes are stored only on this phone. Jotter has no ads, no analytics, no trackers and no servers. It doesn't ask for any permission. If you uninstall it, your notes go with it, so export them first if you want to keep a copy.

Jotter is a showcase app for Twila, a language for building native mobile apps. It's free and always will be.
```

**App category:** Productivity

**Tags (pick up to 5 in the console):** Notes, Productivity, Note taking, Memo, Offline

**Contact email:** the developer account's support address (owner to fill in)

**Website:** https://twila.dev/showcase/

**Privacy policy URL:** https://twila.dev/showcase/jotter/privacy

## Graphics

| Asset | File | Spec |
| --- | --- | --- |
| App icon | `store/icon-512.png` | 512 x 512 PNG |
| Feature graphic | `store/feature-graphic.png` | 1024 x 500 PNG |
| Phone screenshots | `store/screenshots/*.png` from `store/screenshots.sh` | 2 to 8, 9:16, at least 1080 px tall |

Screenshots to take (the script takes them in this order):

1. `01-list.png`: the notes list with a pinned note and a few others
2. `02-editor.png`: a note open in the editor, word count showing
3. `03-search.png`: a search narrowing the list
4. `04-swipe-undo.png`: a note just deleted, with Undo
5. `05-about.png`: About, "Your notes are yours"
6. `06-dark.png`: the list in dark mode

## Content rating (IARC questionnaire)

- Category: Utility, productivity, communication or other
- Violence, sexuality, language, controlled substances, gambling: No to all
- Does the app let users interact or exchange content with other users? No
- Does the app share the user's current physical location with other users? No
- Does the app allow users to purchase digital goods? No
- Is the app a web browser or search engine? No
- Expected rating: Everyone / PEGI 3

## Target audience and content

- Target age groups: 13 to 15, 16 to 17, 18 and over (not designed for children; nothing in it is unsuitable for them either)
- Appeals to children: No
- Ads: No, the app contains no ads

## Data safety form

- Does your app collect or share any of the required user data types? **No**
- Is all of the user data collected by your app encrypted in transit? Not applicable (nothing is collected or sent)
- Do you provide a way for users to request that their data be deleted? Not applicable; notes are only on the phone and can be deleted in the app (About > Delete all notes) or by uninstalling

Why "no": notes are written to the app's own storage on the phone and never leave it. Jotter makes no network requests and contains no analytics or crash reporting SDKs. Android's own device backup may include app data; that goes to the user's Google account under Google's terms, not to the developer, and Play's form doesn't count it as collection.

## App access

All functionality is available without special access. No login.

## Release notes for 1.0.0

```
First release: notes that save as you type, pinning, search, swipe to delete with undo, share and export. Everything stays on your phone.
```
