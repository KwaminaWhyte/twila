# Agent evals: 2026-12-22-claude-haiku-5-5-run2

50 tasks run, 0 skipped. Made by `scripts/eval.sh`; raw JSON per task beside this file in `raw/`.

| Metric | Result |
|---|---|
| Compiles on the first attempt | **84%** (42/50) |
| Compiles at the end | 100% (50/50) |
| Task fully done (compiles, every grader check passes) | **98%** (49/50) |
| Grader checks passed | 99% (103/104) |
| Average fix-loop iterations (failed checks before the first pass) | 0.2 |
| Average turns | 24.4 |
| Average wall time | 64 s |
| Total cost | $1.21 |

Error codes in failed first attempts: E0126 x3, E0102 x2, E0201 x2, E0203 x1, E0202 x1

| Task | Category | First try | Compiles | Grader | Turns | Time | Cost | Notes |
|---|---|---|---|---|---|---|---|---|
| 01-tip-calculator | new screen | yes | yes | 3/3 | 21 | 79 s | $0.03 |  |
| 02-profile-follow | new screen | yes | yes | 2/2 | 18 | 39 s | $0.02 |  |
| 03-settings-toggles | new screen | yes | yes | 2/2 | 15 | 30 s | $0.02 |  |
| 04-onboarding | navigation | yes | yes | 2/2 | 20 | 47 s | $0.02 |  |
| 05-quantity-stepper | new screen | yes | yes | 2/2 | 25 | 66 s | $0.03 |  |
| 06-signup-validation | form | yes | yes | 3/3 | 24 | 82 s | $0.03 |  |
| 07-login-api | form | yes | yes | 3/3 | 23 | 90 s | $0.03 |  |
| 08-address-form | form | yes | yes | 3/3 | 20 | 50 s | $0.02 |  |
| 09-pin-setup | form | yes | yes | 4/4 | 30 | 77 s | $0.03 |  |
| 10-feedback-form | form | yes | yes | 2/2 | 37 | 96 s | $0.04 |  |
| 11-products-list | list from API | yes | yes | 2/2 | 24 | 87 s | $0.03 |  |
| 12-people-search | list from API | yes | yes | 2/2 | 23 | 67 s | $0.02 |  |
| 13-load-more | list from API | yes | yes | 1/1 | 28 | 101 s | $0.04 |  |
| 14-pull-to-refresh | list from API | yes | yes | 1/1 | 17 | 61 s | $0.02 |  |
| 15-recipe-detail | navigation | yes | yes | 1/1 | 29 | 79 s | $0.03 |  |
| 16-post-comment | list from API | yes | yes | 1/1 | 45 | 100 s | $0.04 |  |
| 17-weather-cities | list from API | yes | yes | 2/2 | 23 | 51 s | $0.02 |  |
| 18-tab-bar | navigation | yes | yes | 1/1 | 28 | 66 s | $0.03 |  |
| 19-contact-call | navigation | no | yes | 2/2 | 28 | 51 s | $0.02 | first: E0102 |
| 20-pick-returns | navigation | yes | yes | 1/1 | 15 | 37 s | $0.02 |  |
| 21-booking-wizard | navigation | no | yes | 2/2 | 22 | 61 s | $0.03 | first: E0126 |
| 22-deep-links | navigation | yes | yes | 3/3 | 20 | 51 s | $0.02 |  |
| 23-back-to-start | navigation | yes | yes | 2/2 | 21 | 47 s | $0.02 |  |
| 24-stored-notes | offline storage | yes | yes | 3/3 | 36 | 97 s | $0.04 |  |
| 25-expenses-db | offline storage | yes | yes | 3/3 | 50 | 159 s | $0.05 |  |
| 26-offline-queue | offline storage | no | yes | 1/1 | 30 | 92 s | $0.03 | first: E0201 |
| 27-cached-prices | offline storage | yes | yes | 2/2 | 31 | 85 s | $0.03 |  |
| 28-saved-preferences | offline storage | yes | yes | 2/2 | 18 | 34 s | $0.02 |  |
| 29-favourites | offline storage | no | yes | 3/3 | 28 | 74 s | $0.03 | first: E0201 E0203 |
| 30-expand-answer | animation | yes | yes | 2/2 | 32 | 69 s | $0.03 |  |
| 31-like-bounce | animation | yes | yes | 2/2 | 11 | 38 s | $0.02 |  |
| 32-swipe-cards | animation | yes | yes | 2/2 | 13 | 62 s | $0.02 |  |
| 33-progress-ring | animation | yes | yes | 3/3 | 16 | 46 s | $0.02 |  |
| 34-tic-tac-toe | game | yes | yes | 2/2 | 22 | 75 s | $0.03 |  |
| 35-catch-game | game | no | yes | 5/5 | 34 | 115 s | $0.04 | first: E0102 |
| 36-quiz | game | yes | yes | 2/2 | 26 | 55 s | $0.02 |  |
| 37-fix-other-syntax | fix from compiler error | yes | yes | 1/1 | 15 | 27 s | $0.01 |  |
| 38-fix-async-errors | fix from compiler error | yes | yes | 2/2 | 25 | 50 s | $0.02 |  |
| 39-fix-optionals | fix from compiler error | yes | yes | 1/1 | 14 | 26 s | $0.01 |  |
| 40-fix-new-enum-case | fix from compiler error | yes | yes | 1/1 | 17 | 23 s | $0.01 |  |
| 41-fix-state-in-view | fix from compiler error | yes | yes | 1/1 | 15 | 23 s | $0.01 |  |
| 42-fix-imports | fix from compiler error | yes | yes | 1/1 | 21 | 28 s | $0.01 |  |
| 43-todos-clear-done | add a feature | yes | yes | 1/2 | 52 | 128 s | $0.03 |  |
| 44-spending-filter | add a feature | no | yes | 2/2 | 34 | 76 s | $0.02 | first: E0126 |
| 45-edit-person | add a feature | yes | yes | 2/2 | 25 | 70 s | $0.03 |  |
| 46-headline-states | add a feature | yes | yes | 3/3 | 24 | 65 s | $0.02 |  |
| 47-translate-shop | localization | yes | yes | 3/3 | 22 | 32 s | $0.01 |  |
| 48-plural-inbox | localization | yes | yes | 2/2 | 17 | 43 s | $0.02 |  |
| 49-accessible-player | accessibility | no | yes | 2/2 | 14 | 34 s | $0.02 | first: E0126 |
| 50-accessible-form | accessibility | no | yes | 2/2 | 20 | 52 s | $0.03 | first: E0202 |

`*`: the agent never ran the compiler after editing, so its first attempt is its final answer.
