# Rock Dodge: Google Play listing

Everything the Play Console asks for, ready to paste. Status: ready to upload, not on the store yet.

## Store listing

**App name** (30 max, 22 used)

```
Rock Dodge: Space Dash
```

**Short description** (80 max, 68 used)

```
Tilt or touch to steer through falling rocks. How long can you last?
```

**Full description** (4000 max)

```
Rock Dodge is a one-thumb arcade game. Steer your ship through a storm of falling rocks and see how long you can last.

Tilt your phone to fly, or hold a finger where you want the ship to go. The rocks come faster the longer you survive, and a new level every 15 seconds tells you it's getting harder. One hit and the run is over.

- Quick runs, perfect for a spare minute
- Tilt or touch controls
- Your best time is saved on your phone
- Sound and vibration you can turn off
- Leave the app and the game pauses
- Share your time with friends

No ads, no in-app purchases, no accounts and no tracking. Rock Dodge works offline and never goes online.

Rock Dodge is a showcase app for Twila, a language for building native mobile apps and games.
```

**App category:** Game > Arcade

**Tags:** Arcade, Casual, Offline, Single player, Space

**Contact email:** the developer account's support address (owner to fill in)

**Website:** https://twila.dev/showcase/

**Privacy policy URL:** https://twila.dev/showcase/dodge/privacy

## Graphics

| Asset | File | Spec |
| --- | --- | --- |
| App icon | `store/icon-512.png` | 512 x 512 PNG |
| Feature graphic | `store/feature-graphic.png` | 1024 x 500 PNG |
| Phone screenshots | `store/screenshots/*.png` from `store/screenshots.sh` | 2 to 8, 9:16, at least 1080 px tall |

Screenshots to take (the script takes them in this order):

1. `01-menu.png`: the title screen with a best time
2. `02-play.png`: a run under way, rocks falling, the timer showing
3. `03-play-later.png`: a later level, more rocks
4. `04-game-over.png`: the result with "New best!"
5. `05-how-to.png`: How to play

The web preview doesn't run games, so these come from the emulator only.

## Content rating (IARC questionnaire)

- Category: Game
- Violence: No. (The ship hits a rock and the run ends; no characters, no blood, no harm shown)
- Fear, sexuality, language, controlled substances: No
- Gambling or simulated gambling: No
- Interaction between users: No
- Shares location: No
- Digital purchases: No
- Expected rating: Everyone / PEGI 3

## Target audience and content

- Target age groups: 13 to 15, 16 to 17, 18 and over. Picking an age group under 13 puts the app under the Families policy, which it would meet (no ads, no data collected), but that adds a review; start without it.
- Appeals to children: it could; answer honestly in the console. Nothing in the app is unsuitable for them.
- Ads: No

## Data safety form

- Does your app collect or share any of the required user data types? **No**
- Encrypted in transit: Not applicable
- Deletion requests: Not applicable; the best time is on the phone and goes with the app

Why "no": the best time, games played and the sound and vibration switches are stored on the phone. The game makes no network requests and has no analytics, ads or crash reporting SDKs. "Share my time" opens Android's share sheet with text the player then chooses to send; the app itself sends nothing.

## App access

All functionality is available without special access.

## Release notes for 1.0.0

```
First release: tilt or touch steering, levels that speed up, a saved best time, sound and vibration switches.
```
