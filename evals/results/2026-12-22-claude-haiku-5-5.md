# Agent evals: 2026-12-22-claude-haiku-5-5

50 tasks run, 0 skipped. Made by `scripts/eval.sh`; raw JSON per task beside this file in `raw/`.

| Metric | Result |
|---|---|
| Compiles on the first attempt | **94%** (47/50) |
| Compiles at the end | 100% (50/50) |
| Task fully done (compiles, every grader check passes) | **94%** (47/50) |
| Grader checks passed | 97% (101/104) |
| Average fix-loop iterations (failed checks before the first pass) | 0.1 |
| Average turns | 25.8 |
| Average wall time | 68 s |
| Total cost | $1.23 |

Error codes in failed first attempts: E0301 x2, E0601 x1

| Task | Category | First try | Compiles | Grader | Turns | Time | Cost | Notes |
|---|---|---|---|---|---|---|---|---|
| 01-tip-calculator | new screen | yes | yes | 3/3 | 21 | 61 s | $0.02 |  |
| 02-profile-follow | new screen | yes | yes | 2/2 | 17 | 32 s | $0.02 |  |
| 03-settings-toggles | new screen | yes | yes | 2/2 | 27 | 68 s | $0.03 |  |
| 04-onboarding | navigation | yes | yes | 2/2 | 21 | 49 s | $0.02 |  |
| 05-quantity-stepper | new screen | yes | yes | 2/2 | 35 | 88 s | $0.02 |  |
| 06-signup-validation | form | yes | yes | 3/3 | 26 | 83 s | $0.03 |  |
| 07-login-api | form | yes | yes | 3/3 | 21 | 73 s | $0.03 |  |
| 08-address-form | form | yes | yes | 3/3 | 24 | 57 s | $0.03 |  |
| 09-pin-setup | form | yes | yes | 4/4 | 16 | 42 s | $0.02 |  |
| 10-feedback-form | form | no | yes | 2/2 | 35 | 93 s | $0.03 | first: E0301 |
| 11-products-list | list from API | yes | yes | 2/2 | 24 | 92 s | $0.03 |  |
| 12-people-search | list from API | yes | yes | 2/2 | 25 | 80 s | $0.03 |  |
| 13-load-more | list from API | yes | yes | 1/1 | 25 | 78 s | $0.03 |  |
| 14-pull-to-refresh | list from API | yes | yes | 1/1 | 31 | 73 s | $0.02 |  |
| 15-recipe-detail | navigation | yes | yes | 1/1 | 26 | 81 s | $0.03 |  |
| 16-post-comment | list from API | yes | yes | 1/1 | 31 | 86 s | $0.03 |  |
| 17-weather-cities | list from API | yes | yes | 2/2 | 30 | 93 s | $0.03 |  |
| 18-tab-bar | navigation | yes | yes | 1/1 | 20 | 46 s | $0.02 |  |
| 19-contact-call | navigation | no | yes | 2/2 | 27 | 72 s | $0.03 | first: E0601 |
| 20-pick-returns | navigation | no | yes | 1/1 | 19 | 39 s | $0.02 | first: E0301 |
| 21-booking-wizard | navigation | yes | yes | 2/2 | 28 | 97 s | $0.03 |  |
| 22-deep-links | navigation | yes | yes | 2/3 | 31 | 71 s | $0.02 |  |
| 23-back-to-start | navigation | yes | yes | 2/2 | 23 | 49 s | $0.02 |  |
| 24-stored-notes | offline storage | yes | yes | 3/3 | 27 | 52 s | $0.03 |  |
| 25-expenses-db | offline storage | yes | yes | 3/3 | 24 | 62 s | $0.03 |  |
| 26-offline-queue | offline storage | yes | yes | 1/1 | 27 | 102 s | $0.04 |  |
| 27-cached-prices | offline storage | yes | yes | 2/2 | 45 | 110 s | $0.05 |  |
| 28-saved-preferences | offline storage | yes | yes | 2/2 | 15 | 24 s | $0.02 |  |
| 29-favourites | offline storage | yes | yes | 3/3 | 24 | 70 s | $0.03 |  |
| 30-expand-answer | animation | yes | yes | 1/2 | 34 | 80 s | $0.02 |  |
| 31-like-bounce | animation | yes | yes | 2/2 | 23 | 65 s | $0.03 |  |
| 32-swipe-cards | animation | yes | yes | 2/2 | 41 | 125 s | $0.04 |  |
| 33-progress-ring | animation | yes | yes | 3/3 | 18 | 54 s | $0.02 |  |
| 34-tic-tac-toe | game | yes | yes | 2/2 | 22 | 60 s | $0.02 |  |
| 35-catch-game | game | yes | yes | 5/5 | 33 | 134 s | $0.04 |  |
| 36-quiz | game | yes | yes | 2/2 | 22 | 56 s | $0.02 |  |
| 37-fix-other-syntax | fix from compiler error | yes | yes | 1/1 | 13 | 18 s | $0.01 |  |
| 38-fix-async-errors | fix from compiler error | yes | yes | 2/2 | 43 | 119 s | $0.03 |  |
| 39-fix-optionals | fix from compiler error | yes | yes | 1/1 | 19 | 27 s | $0.01 |  |
| 40-fix-new-enum-case | fix from compiler error | yes | yes | 1/1 | 16 | 26 s | $0.01 |  |
| 41-fix-state-in-view | fix from compiler error | yes | yes | 1/1 | 17 | 24 s | $0.01 |  |
| 42-fix-imports | fix from compiler error | yes | yes | 1/1 | 20 | 30 s | $0.01 |  |
| 43-todos-clear-done | add a feature | yes | yes | 1/2 | 60 | 131 s | $0.03 |  |
| 44-spending-filter | add a feature | yes | yes | 2/2 | 28 | 64 s | $0.02 |  |
| 45-edit-person | add a feature | yes | yes | 2/2 | 27 | 71 s | $0.03 |  |
| 46-headline-states | add a feature | yes | yes | 3/3 | 23 | 66 s | $0.02 |  |
| 47-translate-shop | localization | yes | yes | 3/3 | 31 | 64 s | $0.01 |  |
| 48-plural-inbox | localization | yes | yes | 2/2 | 19 | 46 s | $0.02 |  |
| 49-accessible-player | accessibility | yes | yes | 2/2 | 17 | 41 s | $0.02 |  |
| 50-accessible-form | accessibility | yes | yes | 2/2 | 19 | 51 s | $0.02 |  |

`*`: the agent never ran the compiler after editing, so its first attempt is its final answer.
