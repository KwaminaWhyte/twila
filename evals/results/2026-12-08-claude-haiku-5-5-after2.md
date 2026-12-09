# Agent evals: 2026-12-08-claude-haiku-5-5-after2

50 tasks run, 0 skipped. Made by `scripts/eval.sh`; raw JSON per task beside this file in `raw/`.

| Metric | Result |
|---|---|
| Compiles on the first attempt | **68%** (34/50) |
| Compiles at the end | 100% (50/50) |
| Task fully done (compiles, every grader check passes) | **100%** (50/50) |
| Grader checks passed | 100% (104/104) |
| Average fix-loop iterations (failed checks before the first pass) | 0.5 |
| Average turns | 31.4 |
| Average wall time | 82 s |
| Total cost | $1.23 |

Error codes in failed first attempts: E0102 x5, E0603 x3, E0202 x3, E0601 x2, E0104 x2, E0126 x2, E0124 x1, E0127 x1

| Task | Category | First try | Compiles | Grader | Turns | Time | Cost | Notes |
|---|---|---|---|---|---|---|---|---|
| 01-tip-calculator | new screen | no | yes | 3/3 | 31 | 95 s | $0.04 | first: E0601 |
| 02-profile-follow | new screen | yes | yes | 2/2 | 22 | 52 s | $0.02 |  |
| 03-settings-toggles | new screen | yes | yes | 2/2 | 16 | 32 s | $0.02 |  |
| 04-onboarding | navigation | no | yes | 2/2 | 25 | 71 s | $0.02 | first: E0104 |
| 05-quantity-stepper | new screen | yes | yes | 2/2 | 35 | 76 s | $0.03 |  |
| 06-signup-validation | form | yes | yes | 3/3 | 16 | 65 s | $0.02 |  |
| 07-login-api | form | yes | yes | 3/3 | 54 | 130 s | $0.05 |  |
| 08-address-form | form | yes | yes | 3/3 | 28 | 78 s | $0.02 |  |
| 09-pin-setup | form | yes | yes | 4/4 | 20 | 65 s | $0.02 |  |
| 10-feedback-form | form | yes | yes | 2/2 | 29 | 92 s | $0.03 |  |
| 11-products-list | list from API | yes | yes | 2/2 | 19 | 64 s | $0.02 |  |
| 12-people-search | list from API | yes | yes | 2/2 | 35 | 84 s | $0.02 |  |
| 13-load-more | list from API | yes | yes | 1/1 | 36 | 115 s | $0.03 |  |
| 14-pull-to-refresh | list from API | yes | yes | 1/1 | 36 | 101 s | $0.04 |  |
| 15-recipe-detail | navigation | yes | yes | 1/1 | 23 | 67 s | $0.02 |  |
| 16-post-comment | list from API | no | yes | 1/1 | 100 | 222 s | $0.05 | first: E0102 |
| 17-weather-cities | list from API | no | yes | 2/2 | 26 | 87 s | $0.03 | first: E0603 |
| 18-tab-bar | navigation | yes | yes | 1/1 | 30 | 91 s | $0.03 |  |
| 19-contact-call | navigation | no | yes | 2/2 | 45 | 138 s | $0.04 | first: E0124 E0126 |
| 20-pick-returns | navigation | no | yes | 1/1 | 47 | 101 s | $0.02 | first: E0127 |
| 21-booking-wizard | navigation | yes | yes | 2/2 | 27 | 81 s | $0.02 |  |
| 22-deep-links | navigation | yes | yes | 3/3 | 22 | 51 s | $0.02 |  |
| 23-back-to-start | navigation | no | yes | 2/2 | 28 | 60 s | $0.01 | first: E0102 |
| 24-stored-notes | offline storage | yes | yes | 3/3 | 31 | 75 s | $0.02 |  |
| 25-expenses-db | offline storage | no | yes | 3/3 | 27 | 71 s | $0.02 | first: E0603 |
| 26-offline-queue | offline storage | yes | yes | 1/1 | 28 | 101 s | $0.04 |  |
| 27-cached-prices | offline storage | yes | yes | 2/2 | 30 | 86 s | $0.03 |  |
| 28-saved-preferences | offline storage | yes | yes | 2/2 | 41 | 76 s | $0.03 |  |
| 29-favourites | offline storage | no | yes | 3/3 | 28 | 86 s | $0.03 | first: E0603 |
| 30-expand-answer | animation | yes | yes | 2/2 | 19 | 40 s | $0.01 |  |
| 31-like-bounce | animation | yes | yes | 2/2 | 23 | 56 s | $0.02 |  |
| 32-swipe-cards | animation | yes | yes | 2/2 | 29 | 108 s | $0.03 |  |
| 33-progress-ring | animation | yes | yes | 3/3 | 29 | 55 s | $0.02 |  |
| 34-tic-tac-toe | game | no | yes | 2/2 | 35 | 116 s | $0.04 | first: E0126 E0202 |
| 35-catch-game | game | no | yes | 5/5 | 32 | 106 s | $0.03 | first: E0102 E0202 |
| 36-quiz | game | no | yes | 2/2 | 32 | 107 s | $0.03 | first: E0104 |
| 37-fix-other-syntax | fix from compiler error | yes | yes | 1/1 | 15 | 27 s | $0.01 |  |
| 38-fix-async-errors | fix from compiler error | yes | yes | 2/2 | 56 | 164 s | $0.04 |  |
| 39-fix-optionals | fix from compiler error | yes | yes | 1/1 | 16 | 27 s | $0.01 |  |
| 40-fix-new-enum-case | fix from compiler error | yes | yes | 1/1 | 20 | 33 s | $0.01 |  |
| 41-fix-state-in-view | fix from compiler error | yes | yes | 1/1 | 15 | 20 s | $0.01 |  |
| 42-fix-imports | fix from compiler error | yes | yes | 1/1 | 21 | 24 s | $0.01 |  |
| 43-todos-clear-done | add a feature | no | yes | 2/2 | 53 | 89 s | $0.02 | first: E0202 |
| 44-spending-filter | add a feature | yes | yes | 2/2 | 27 | 66 s | $0.02 |  |
| 45-edit-person | add a feature | no | yes | 2/2 | 46 | 128 s | $0.03 | first: E0102 |
| 46-headline-states | add a feature | yes | yes | 3/3 | 46 | 124 s | $0.03 |  |
| 47-translate-shop | localization | yes | yes | 3/3 | 28 | 58 s | $0.02 |  |
| 48-plural-inbox | localization | no | yes | 2/2 | 42 | 117 s | $0.02 | first: E0102 |
| 49-accessible-player | accessibility | yes | yes | 2/2 | 22 | 50 s | $0.01 |  |
| 50-accessible-form | accessibility | no | yes | 2/2 | 28 | 76 s | $0.02 | first: E0601 |

`*`: the agent never ran the compiler after editing, so its first attempt is its final answer.
