# Agent evals: 2026-12-22-rn-claude-haiku-5-5

38 tasks run, 0 skipped. Made by `scripts/eval.sh`; raw JSON per task beside this file in `raw/`.

| Metric | Result |
|---|---|
| Compiles on the first attempt | **97%** (37/38) |
| Compiles at the end | 100% (38/38) |
| Task fully done (compiles, every grader check passes) | **100%** (38/38) |
| Grader checks passed | 100% (38/38) |
| Average fix-loop iterations (failed checks before the first pass) | 0.0 |
| Average turns | 21.1 |
| Average wall time | 63 s |
| Total cost | $0.44 |

| Task | Category | First try | Compiles | Grader | Turns | Time | Cost | Notes |
|---|---|---|---|---|---|---|---|---|
| 01-tip-calculator | new screen | yes | yes | 1/1 | 27 | 91 s | $0.02 |  |
| 02-profile-follow | new screen | yes | yes | 1/1 | 14 | 43 s | $0.01 |  |
| 03-settings-toggles | new screen | yes | yes | 1/1 | 9 | 25 s | $0.00 |  |
| 04-onboarding | navigation | yes | yes | 1/1 | 32 | 75 s | $0.02 |  |
| 05-quantity-stepper | new screen | yes | yes | 1/1 | 15 | 36 s | $0.01 |  |
| 06-signup-validation | form | yes | yes | 1/1 | 25 | 74 s | $0.01 |  |
| 07-login-api | form | yes | yes | 1/1 | 12 | 38 s | $0.01 |  |
| 08-address-form | form | yes | yes | 1/1 | 14 | 44 s | $0.01 |  |
| 09-pin-setup | form | yes | yes | 1/1 | 19 | 43 s | $0.01 |  |
| 10-feedback-form | form | yes | yes | 1/1 | 13 | 32 s | $0.01 |  |
| 11-products-list | list from API | yes | yes | 1/1 | 13 | 36 s | $0.01 |  |
| 12-people-search | list from API | yes | yes | 1/1 | 20 | 51 s | $0.01 |  |
| 13-load-more | list from API | yes | yes | 1/1 | 21 | 66 s | $0.01 |  |
| 14-pull-to-refresh | list from API | yes | yes | 1/1 | 14 | 45 s | $0.01 |  |
| 15-recipe-detail | navigation | yes | yes | 1/1 | 26 | 86 s | $0.01 |  |
| 16-post-comment | list from API | yes | yes | 1/1 | 13 | 37 s | $0.01 |  |
| 17-weather-cities | list from API | yes | yes | 1/1 | 12 | 31 s | $0.01 |  |
| 18-tab-bar | navigation | yes | yes | 1/1 | 42 | 116 s | $0.02 |  |
| 19-contact-call | navigation | yes | yes | 1/1 | 37 | 84 s | $0.02 |  |
| 20-pick-returns | navigation | yes | yes | 1/1 | 27 | 67 s | $0.01 |  |
| 21-booking-wizard | navigation | yes | yes | 1/1 | 13 | 39 s | $0.01 |  |
| 22-deep-links | navigation | yes | yes | 1/1 | 37 | 114 s | $0.02 |  |
| 23-back-to-start | navigation | yes | yes | 1/1 | 32 | 59 s | $0.01 |  |
| 24-stored-notes | offline storage | yes | yes | 1/1 | 29 | 94 s | $0.02 |  |
| 25-expenses-db | offline storage | yes | yes | 1/1 | 20 | 62 s | $0.01 |  |
| 26-offline-queue | offline storage | yes | yes | 1/1 | 39 | 158 s | $0.03 |  |
| 27-cached-prices | offline storage | yes | yes | 1/1 | 17 | 57 s | $0.01 |  |
| 28-saved-preferences | offline storage | yes | yes | 1/1 | 19 | 57 s | $0.01 |  |
| 29-favourites | offline storage | yes | yes | 1/1 | 37 | 113 s | $0.02 |  |
| 30-expand-answer | animation | yes | yes | 1/1 | 16 | 39 s | $0.01 |  |
| 31-like-bounce | animation | yes | yes | 1/1 | 14 | 42 s | $0.01 |  |
| 32-swipe-cards | animation | yes | yes | 1/1 | 16 | 67 s | $0.01 |  |
| 33-progress-ring | animation | yes | yes | 1/1 | 18 | 52 s | $0.01 |  |
| 34-tic-tac-toe | game | yes | yes | 1/1 | 14 | 38 s | $0.01 |  |
| 35-catch-game | game | yes | yes | 1/1 | 22 | 132 s | $0.02 |  |
| 36-quiz | game | yes | yes | 1/1 | 13 | 41 s | $0.01 |  |
| 48-plural-inbox | localization | yes | yes | 1/1 | 18 | 43 s | $0.01 |  |
| 50-accessible-form | accessibility | no | yes | 1/1 | 23 | 81 s | $0.01 |  |

`*`: the agent never ran the compiler after editing, so its first attempt is its final answer.
