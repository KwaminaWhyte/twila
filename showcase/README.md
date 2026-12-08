# Showcase apps

Three finished apps for Google Play, each a project in the ADR-046 layout (code in `app/`, `twila.toml`, `assets/` and `store/` beside it):

| App | What it is | Play title |
| --- | --- | --- |
| [jotter](jotter/) | Offline-first notes: everything on the phone, no server | Jotter: Offline Notes |
| [dodge](dodge/) | An arcade game: tilt or touch through falling rocks | Rock Dodge: Space Dash |
| [till](till/) | A checkout demo: cart, mobile money or card, every failure, receipts | Till: Checkout Flow Demo |

Status: ready to upload, not on the store yet. The site's [Showcase page](../site/docs/showcase/index.md) says the same.

## Each app

From the app's folder:

```sh
twila check app/ && twila fmt --check app/ && twila test
twila dev --web                  # Jotter and Till; games don't run in the web preview
twila build android --release    # the signed .aab, in build/android/app/app/build/outputs/bundle/release/
```

- `store/listing.md`: title, descriptions, category, content rating, data safety and target audience answers, release notes
- `store/icon-512.png`, `store/feature-graphic.png`: Play's graphics
- `store/screenshots.sh`: takes the phone screenshots on an emulator (`DRY=1` checks its steps headless)
- Privacy policies: `site/docs/showcase/<app>/privacy.md`, served at `https://twila.dev/showcase/<app>/privacy`

## Upload keys

Each app has its own upload keystore, outside every repo, in `~/.twila-keys/<app>/upload.jks` with its password in `~/.twila-keys/<app>/password` (both `chmod 600`). `twila.toml`'s `[android] keystore` points at it. Back both files up somewhere safe, such as a password manager: Google Play only takes updates signed with the same key.

## Art

`python3 showcase/make-art.py` draws every icon, logo (light and `~dark`, ADR-047) and store graphic from SVG with `rsvg-convert`. Rock Dodge's sprites and sounds come from `dodge/assets-src/make.py`.
