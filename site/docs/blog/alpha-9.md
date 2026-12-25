---
title: Twila 0.1.0-alpha.9
description: The ninth alpha of Twila fixes a slow list change that alpha.8 left in release apps.
prev: { text: Twila 0.1.0-alpha.10, link: /blog/alpha-10 }
next: { text: Twila 0.1.0-alpha.8, link: /blog/alpha-8 }
---

# Twila 0.1.0-alpha.9

*Released 25 December 2026.*

Upgrade with `brew upgrade twila`, or run the [install script](/docs/install) again, then build your app again. Nothing in the language changed, so your code needs no edits.

## Release apps still copied a list

alpha.8 stopped copying the whole list on every change. In `twila test` and `twila dev` that was true. In a release app, a change that read the row first still copied every row:

```twl
for i in 0..<rows.count {
  rows[i].done = !rows[i].done
}
```

Release code kept hold of the list it had read, so the change saw two owners and made a copy. It now lets go of a value as soon as it has read it. On a Galaxy S24, over 20,000 rows:

| | alpha.7 | alpha.8 | alpha.9 |
| --- | --- | --- | --- |
| `rows[i].done = !rows[i].done` | 3.63 s | 3.59 s | 0.014 s |

We found it by running alpha.8 as a release app on a phone. The earlier numbers came from `twila test`, which never had the problem. [Every number from that run](https://github.com/KwaminaWhyte/twila/blob/main/bench/results/2026-12-25-galaxy-scg25-alpha8.md), next to React Native and Flutter, is in the repository.

If your app changes rows this way, build it again with alpha.9. The longer the list, the more it gains.
