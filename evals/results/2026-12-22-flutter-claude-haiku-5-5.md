# Agent evals: 2026-12-22-flutter-claude-haiku-5-5

38 tasks run, 0 skipped. Made by `scripts/eval.sh`; raw JSON per task beside this file in `raw/`.

| Metric | Result |
|---|---|
| Compiles on the first attempt | **92%** (35/38) |
| Compiles at the end | 100% (38/38) |
| Task fully done (compiles, every grader check passes) | **100%** (38/38) |
| Grader checks passed | 100% (38/38) |
| Average fix-loop iterations (failed checks before the first pass) | 0.1 |
| Average turns | 18.5 |
| Average wall time | 81 s |
| Total cost | $0.45 |

| Task | Category | First try | Compiles | Grader | Turns | Time | Cost | Notes |
|---|---|---|---|---|---|---|---|---|
| 01-tip-calculator | new screen | yes | yes | 1/1 | 13 | 46 s | $0.01 |  |
| 02-profile-follow | new screen | yes | yes | 1/1 | 16 | 90 s | $0.01 |  |
| 03-settings-toggles | new screen | yes | yes | 1/1 | 11 | 36 s | $0.01 |  |
| 04-onboarding | navigation | yes | yes | 1/1 | 15 | 53 s | $0.01 |  |
| 05-quantity-stepper | new screen | yes | yes | 1/1 | 17 | 60 s | $0.01 |  |
| 06-signup-validation | form | yes | yes | 1/1 | 19 | 56 s | $0.01 |  |
| 07-login-api | form | yes | yes | 1/1 | 17 | 74 s | $0.01 |  |
| 08-address-form | form | yes | yes | 1/1 | 15 | 62 s | $0.01 |  |
| 09-pin-setup | form | yes | yes | 1/1 | 20 | 93 s | $0.01 |  |
| 10-feedback-form | form | yes | yes | 1/1 | 17 | 68 s | $0.01 |  |
| 11-products-list | list from API | yes | yes | 1/1 | 18 | 64 s | $0.01 |  |
| 12-people-search | list from API | yes | yes | 1/1 | 22 | 58 s | $0.01 |  |
| 13-load-more | list from API | yes | yes | 1/1 | 19 | 70 s | $0.01 |  |
| 14-pull-to-refresh | list from API | yes | yes | 1/1 | 17 | 50 s | $0.01 |  |
| 15-recipe-detail | navigation | no | yes | 1/1 | 24 | 68 s | $0.01 |  |
| 16-post-comment | list from API | yes | yes | 1/1 | 18 | 52 s | $0.01 |  |
| 17-weather-cities | list from API | yes | yes | 1/1 | 16 | 72 s | $0.01 |  |
| 18-tab-bar | navigation | yes | yes | 1/1 | 18 | 48 s | $0.01 |  |
| 19-contact-call | navigation | yes | yes | 1/1 | 16 | 41 s | $0.01 |  |
| 20-pick-returns | navigation | yes | yes | 1/1 | 16 | 42 s | $0.01 |  |
| 21-booking-wizard | navigation | yes | yes | 1/1 | 13 | 47 s | $0.01 |  |
| 22-deep-links | navigation | yes | yes | 1/1 | 31 | 98 s | $0.02 |  |
| 23-back-to-start | navigation | yes | yes | 1/1 | 18 | 44 s | $0.01 |  |
| 24-stored-notes | offline storage | yes | yes | 1/1 | 14 | 54 s | $0.01 |  |
| 25-expenses-db | offline storage | yes | yes | 1/1 | 16 | 71 s | $0.01 |  |
| 26-offline-queue | offline storage | yes | yes | 1/1 | 31 | 740 s | $0.03 |  |
| 27-cached-prices | offline storage | yes | yes | 1/1 | 22 | 82 s | $0.02 |  |
| 28-saved-preferences | offline storage | no | yes | 1/1 | 19 | 65 s | $0.01 |  |
| 29-favourites | offline storage | yes | yes | 1/1 | 21 | 66 s | $0.01 |  |
| 30-expand-answer | animation | yes | yes | 1/1 | 16 | 49 s | $0.01 |  |
| 31-like-bounce | animation | yes | yes | 1/1 | 16 | 50 s | $0.01 |  |
| 32-swipe-cards | animation | yes | yes | 1/1 | 16 | 59 s | $0.01 |  |
| 33-progress-ring | animation | yes | yes | 1/1 | 17 | 56 s | $0.01 |  |
| 34-tic-tac-toe | game | yes | yes | 1/1 | 16 | 51 s | $0.01 |  |
| 35-catch-game | game | yes | yes | 1/1 | 35 | 161 s | $0.03 |  |
| 36-quiz | game | yes | yes | 1/1 | 18 | 47 s | $0.01 |  |
| 48-plural-inbox | localization | yes | yes | 1/1 | 23 | 68 s | $0.01 |  |
| 50-accessible-form | accessibility | no | yes | 1/1 | 16 | 64 s | $0.01 |  |

`*`: the agent never ran the compiler after editing, so its first attempt is its final answer.
