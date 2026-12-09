# Agent evals: 2026-12-08-claude-haiku-5-5-after

50 tasks run, 0 skipped. Made by `scripts/eval.sh`; raw JSON per task beside this file in `raw/`.

| Metric | Result |
|---|---|
| Compiles on the first attempt | **74%** (37/50) |
| Compiles at the end | 100% (50/50) |
| Task fully done (compiles, every grader check passes) | **100%** (50/50) |
| Grader checks passed | 100% (104/104) |
| Average fix-loop iterations (failed checks before the first pass) | 0.4 |
| Average turns | 28.1 |
| Average wall time | 74 s |
| Total cost | $1.15 |

Error codes in failed first attempts: E0603 x5, E0104 x3, E0102 x2, E0203 x2, E0202 x2, E0126 x2, E0103 x1, E0205 x1, E0201 x1, E0601 x1, E0301 x1, E0134 x1, E0106 x1

| Task | Category | First try | Compiles | Grader | Turns | Time | Cost | Notes |
|---|---|---|---|---|---|---|---|---|
| 01-tip-calculator | new screen | yes | yes | 3/3 | 29 | 80 s | $0.03 |  |
| 02-profile-follow | new screen | yes | yes | 2/2 | 19 | 43 s | $0.02 |  |
| 03-settings-toggles | new screen | yes | yes | 2/2 | 25 | 58 s | $0.02 |  |
| 04-onboarding | navigation | no | yes | 2/2 | 28 | 71 s | $0.02 | first: E0104 |
| 05-quantity-stepper | new screen | yes | yes | 2/2 | 30 | 79 s | $0.03 |  |
| 06-signup-validation | form | yes | yes | 3/3 | 28 | 83 s | $0.02 |  |
| 07-login-api | form | yes | yes | 3/3 | 40 | 106 s | $0.03 |  |
| 08-address-form | form | yes | yes | 3/3 | 25 | 74 s | $0.02 |  |
| 09-pin-setup | form | yes | yes | 4/4 | 21 | 65 s | $0.02 |  |
| 10-feedback-form | form | yes | yes | 2/2 | 24 | 72 s | $0.03 |  |
| 11-products-list | list from API | yes | yes | 2/2 | 20 | 75 s | $0.03 |  |
| 12-people-search | list from API | yes | yes | 2/2 | 26 | 83 s | $0.03 |  |
| 13-load-more | list from API | yes | yes | 1/1 | 47 | 144 s | $0.04 |  |
| 14-pull-to-refresh | list from API | no | yes | 1/1 | 49 | 88 s | $0.02 | first: E0102 E0103 E0104 E0203 E0205 |
| 15-recipe-detail | navigation | no | yes | 1/1 | 32 | 88 s | $0.03 | first: E0603 |
| 16-post-comment | list from API | yes | yes | 1/1 | 26 | 80 s | $0.02 |  |
| 17-weather-cities | list from API | yes | yes | 2/2 | 26 | 104 s | $0.03 |  |
| 18-tab-bar | navigation | no | yes | 1/1 | 37 | 87 s | $0.02 | first: E0201 E0202 |
| 19-contact-call | navigation | no | yes | 2/2 | 38 | 94 s | $0.03 | first: E0601 |
| 20-pick-returns | navigation | yes | yes | 1/1 | 23 | 54 s | $0.02 |  |
| 21-booking-wizard | navigation | yes | yes | 2/2 | 21 | 68 s | $0.03 |  |
| 22-deep-links | navigation | yes | yes | 3/3 | 29 | 61 s | $0.02 |  |
| 23-back-to-start | navigation | yes | yes | 2/2 | 28 | 71 s | $0.02 |  |
| 24-stored-notes | offline storage | no | yes | 3/3 | 36 | 99 s | $0.02 | first: E0102 E0203 E0603 |
| 25-expenses-db | offline storage | yes | yes | 3/3 | 21 | 62 s | $0.02 |  |
| 26-offline-queue | offline storage | no | yes | 1/1 | 27 | 64 s | $0.02 | first: E0301 |
| 27-cached-prices | offline storage | yes | yes | 2/2 | 37 | 116 s | $0.03 |  |
| 28-saved-preferences | offline storage | yes | yes | 2/2 | 35 | 66 s | $0.02 |  |
| 29-favourites | offline storage | no | yes | 3/3 | 43 | 104 s | $0.04 | first: E0603 |
| 30-expand-answer | animation | yes | yes | 2/2 | 15 | 34 s | $0.02 |  |
| 31-like-bounce | animation | yes | yes | 2/2 | 20 | 63 s | $0.02 |  |
| 32-swipe-cards | animation | yes | yes | 2/2 | 26 | 99 s | $0.03 |  |
| 33-progress-ring | animation | yes | yes | 3/3 | 31 | 89 s | $0.03 |  |
| 34-tic-tac-toe | game | no | yes | 2/2 | 40 | 108 s | $0.04 | first: E0126 |
| 35-catch-game | game | no | yes | 5/5 | 52 | 158 s | $0.05 | first: E0126 E0134 |
| 36-quiz | game | no | yes | 2/2 | 30 | 80 s | $0.03 | first: E0104 E0603 |
| 37-fix-other-syntax | fix from compiler error | yes | yes | 1/1 | 13 | 23 s | $0.01 |  |
| 38-fix-async-errors | fix from compiler error | yes | yes | 2/2 | 30 | 79 s | $0.02 |  |
| 39-fix-optionals | fix from compiler error | yes | yes | 1/1 | 17 | 29 s | $0.01 |  |
| 40-fix-new-enum-case | fix from compiler error | yes | yes | 1/1 | 17 | 38 s | $0.02 |  |
| 41-fix-state-in-view | fix from compiler error | yes | yes | 1/1 | 17 | 26 s | $0.01 |  |
| 42-fix-imports | fix from compiler error | no | yes | 1/1 | 21 | 29 s | $0.01 | first: E0106 E0603 |
| 43-todos-clear-done | add a feature | yes | yes | 2/2 | 22 | 54 s | $0.01 |  |
| 44-spending-filter | add a feature | yes | yes | 2/2 | 21 | 49 s | $0.01 |  |
| 45-edit-person | add a feature | yes | yes | 2/2 | 27 | 68 s | $0.01 |  |
| 46-headline-states | add a feature | yes | yes | 3/3 | 28 | 82 s | $0.02 |  |
| 47-translate-shop | localization | yes | yes | 3/3 | 23 | 36 s | $0.01 |  |
| 48-plural-inbox | localization | yes | yes | 2/2 | 22 | 60 s | $0.02 |  |
| 49-accessible-player | accessibility | no | yes | 2/2 | 37 | 74 s | $0.02 | first: E0202 |
| 50-accessible-form | accessibility | yes | yes | 2/2 | 27 | 78 s | $0.03 |  |

`*`: the agent never ran the compiler after editing, so its first attempt is its final answer.
