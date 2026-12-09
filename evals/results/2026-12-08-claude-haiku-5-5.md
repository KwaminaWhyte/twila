# Agent evals: 2026-12-08-claude-haiku-5-5

50 tasks run, 0 skipped. Made by `scripts/eval.sh`; raw JSON per task beside this file in `raw/`.

| Metric | Result |
|---|---|
| Compiles on the first attempt | **62%** (31/50) |
| Compiles at the end | 100% (50/50) |
| Task fully done (compiles, every grader check passes) | **98%** (49/50) |
| Grader checks passed | 98% (102/104) |
| Average fix-loop iterations (failed checks before the first pass) | 0.5 |
| Average turns | 29.9 |
| Average wall time | 85 s |
| Total cost | $1.35 |

Error codes in failed first attempts: E0102 x7, E0126 x7, E0603 x3, E0306 x2, E0104 x1, E0106 x1, E0202 x1, E0201 x1, E0301 x1, E0203 x1, E0134 x1, E0103 x1

| Task | Category | First try | Compiles | Grader | Turns | Time | Cost | Notes |
|---|---|---|---|---|---|---|---|---|
| 01-tip-calculator | new screen | no | yes | 3/3 | 40 | 135 s | $0.05 | first: E0102 |
| 02-profile-follow | new screen | yes | yes | 2/2 | 22 | 44 s | $0.02 |  |
| 03-settings-toggles | new screen | yes | yes | 2/2 | 26 | 50 s | $0.02 |  |
| 04-onboarding | navigation | no | yes | 2/2 | 29 | 80 s | $0.03 | first: E0104 E0106 |
| 05-quantity-stepper | new screen | yes | yes | 2/2 | 29 | 82 s | $0.03 |  |
| 06-signup-validation | form | yes | yes | 3/3 | 19 | 71 s | $0.02 |  |
| 07-login-api | form | no | yes | 3/3 | 44 | 154 s | $0.05 | first: E0126 E0306 |
| 08-address-form | form | yes | yes | 3/3 | 26 | 80 s | $0.03 |  |
| 09-pin-setup | form | no | yes | 4/4 | 32 | 83 s | $0.02 | first: E0126 |
| 10-feedback-form | form | yes | yes | 2/2 | 30 | 79 s | $0.03 |  |
| 11-products-list | list from API | yes | yes | 2/2 | 48 | 163 s | $0.05 |  |
| 12-people-search | list from API | no | yes | 2/2 | 27 | 71 s | $0.03 | first: E0102 E0306 |
| 13-load-more | list from API | yes | yes | 1/1 | 37 | 151 s | $0.05 |  |
| 14-pull-to-refresh | list from API | yes | yes | 1/1 | 27 | 65 s | $0.02 |  |
| 15-recipe-detail | navigation | no | yes | 1/1 | 30 | 86 s | $0.03 | first: E0603 |
| 16-post-comment | list from API | no | yes | 1/1 | 55 | 170 s | $0.05 | first: E0126 E0202 |
| 17-weather-cities | list from API | yes | yes | 2/2 | 34 | 89 s | $0.03 |  |
| 18-tab-bar | navigation | no | yes | 1/1 | 45 | 74 s | $0.02 | first: E0201 |
| 19-contact-call | navigation | no | yes | 2/2 | 48 | 159 s | $0.05 | first: E0102 |
| 20-pick-returns | navigation | no | yes | 1/1 | 25 | 48 s | $0.01 | first: E0301 |
| 21-booking-wizard | navigation | yes | yes | 2/2 | 20 | 60 s | $0.02 |  |
| 22-deep-links | navigation | yes | yes | 3/3 | 19 | 46 s | $0.02 |  |
| 23-back-to-start | navigation | yes | yes | 2/2 | 37 | 108 s | $0.03 |  |
| 24-stored-notes | offline storage | no | yes | 3/3 | 25 | 82 s | $0.03 | first: E0126 E0603 |
| 25-expenses-db | offline storage | yes | yes | 3/3 | 40 | 127 s | $0.04 |  |
| 26-offline-queue | offline storage | no | yes | 1/1 | 28 | 73 s | $0.02 | first: E0102 |
| 27-cached-prices | offline storage | yes | yes | 2/2 | 29 | 97 s | $0.03 |  |
| 28-saved-preferences | offline storage | yes | yes | 2/2 | 30 | 62 s | $0.02 |  |
| 29-favourites | offline storage | yes | yes | 3/3 | 33 | 91 s | $0.03 |  |
| 30-expand-answer | animation | yes | yes | 2/2 | 13 | 30 s | $0.02 |  |
| 31-like-bounce | animation | no | yes | 2/2 | 20 | 54 s | $0.02 | first: E0102 |
| 32-swipe-cards | animation | yes | yes | 2/2 | 14 | 55 s | $0.02 |  |
| 33-progress-ring | animation | no | yes | 3/3 | 49 | 130 s | $0.04 | first: E0126 E0203 |
| 34-tic-tac-toe | game | no | yes | 2/2 | 28 | 86 s | $0.03 | first: E0126 |
| 35-catch-game | game | no | yes | 5/5 | 44 | 173 s | $0.06 | first: E0102 E0134 |
| 36-quiz | game | no | yes | 0/2 | 31 | 94 s | $0.03 | first: E0603 missing Quiz |
| 37-fix-other-syntax | fix from compiler error | yes | yes | 1/1 | 14 | 25 s | $0.01 |  |
| 38-fix-async-errors | fix from compiler error | no | yes | 2/2 | 69 | 249 s | $0.06 | first: E0102 E0103 |
| 39-fix-optionals | fix from compiler error | yes | yes | 1/1 | 15 | 31 s | $0.01 |  |
| 40-fix-new-enum-case | fix from compiler error | yes | yes | 1/1 | 21 | 42 s | $0.01 |  |
| 41-fix-state-in-view | fix from compiler error | yes | yes | 1/1 | 11 | 19 s | $0.00 |  |
| 42-fix-imports | fix from compiler error | yes | yes | 1/1 | 23 | 36 s | $0.01 |  |
| 43-todos-clear-done | add a feature | yes | yes | 2/2 | 34 | 93 s | $0.02 |  |
| 44-spending-filter | add a feature | yes | yes | 2/2 | 19 | 60 s | $0.02 |  |
| 45-edit-person | add a feature | no | yes | 2/2 | 28 | 73 s | $0.03 | first: E0126 |
| 46-headline-states | add a feature | yes | yes | 3/3 | 23 | 75 s | $0.02 |  |
| 47-translate-shop | localization | yes | yes | 3/3 | 23 | 38 s | $0.01 |  |
| 48-plural-inbox | localization | yes | yes | 2/2 | 36 | 98 s | $0.02 |  |
| 49-accessible-player | accessibility | yes | yes | 2/2 | 24 | 63 s | $0.02 |  |
| 50-accessible-form | accessibility | yes | yes | 2/2 | 20 | 53 s | $0.02 |  |

`*`: the agent never ran the compiler after editing, so its first attempt is its final answer.
