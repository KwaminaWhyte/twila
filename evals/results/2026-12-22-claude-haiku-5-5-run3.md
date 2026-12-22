# Agent evals: 2026-12-22-claude-haiku-5-5-run3

50 tasks run, 0 skipped. Made by `scripts/eval.sh`; raw JSON per task beside this file in `raw/`.

| Metric | Result |
|---|---|
| Compiles on the first attempt | **84%** (42/50) |
| Compiles at the end | 100% (50/50) |
| Task fully done (compiles, every grader check passes) | **100%** (50/50) |
| Grader checks passed | 100% (104/104) |
| Average fix-loop iterations (failed checks before the first pass) | 0.2 |
| Average turns | 25.8 |
| Average wall time | 69 s |
| Total cost | $1.20 |

Error codes in failed first attempts: E0102 x3, E0202 x2, E0103 x1, E0603 x1, E0204 x1, E0205 x1

| Task | Category | First try | Compiles | Grader | Turns | Time | Cost | Notes |
|---|---|---|---|---|---|---|---|---|
| 01-tip-calculator | new screen | no | yes | 3/3 | 34 | 115 s | $0.04 | first: E0102 |
| 02-profile-follow | new screen | yes | yes | 2/2 | 19 | 44 s | $0.02 |  |
| 03-settings-toggles | new screen | yes | yes | 2/2 | 17 | 31 s | $0.02 |  |
| 04-onboarding | navigation | yes | yes | 2/2 | 21 | 59 s | $0.02 |  |
| 05-quantity-stepper | new screen | yes | yes | 2/2 | 27 | 65 s | $0.03 |  |
| 06-signup-validation | form | yes | yes | 3/3 | 21 | 83 s | $0.03 |  |
| 07-login-api | form | yes | yes | 3/3 | 23 | 81 s | $0.03 |  |
| 08-address-form | form | yes | yes | 3/3 | 21 | 51 s | $0.02 |  |
| 09-pin-setup | form | yes | yes | 4/4 | 16 | 45 s | $0.02 |  |
| 10-feedback-form | form | yes | yes | 2/2 | 20 | 57 s | $0.02 |  |
| 11-products-list | list from API | yes | yes | 2/2 | 27 | 72 s | $0.03 |  |
| 12-people-search | list from API | yes | yes | 2/2 | 30 | 99 s | $0.03 |  |
| 13-load-more | list from API | yes | yes | 1/1 | 42 | 135 s | $0.05 |  |
| 14-pull-to-refresh | list from API | yes | yes | 1/1 | 31 | 66 s | $0.02 |  |
| 15-recipe-detail | navigation | yes | yes | 1/1 | 24 | 64 s | $0.03 |  |
| 16-post-comment | list from API | yes | yes | 1/1 | 23 | 69 s | $0.03 |  |
| 17-weather-cities | list from API | no | yes | 2/2 | 31 | 107 s | $0.04 | first: E0102 E0103 |
| 18-tab-bar | navigation | yes | yes | 1/1 | 31 | 81 s | $0.03 |  |
| 19-contact-call | navigation | no | yes | 2/2 | 22 | 53 s | $0.02 | first: E0102 |
| 20-pick-returns | navigation | yes | yes | 1/1 | 26 | 52 s | $0.01 |  |
| 21-booking-wizard | navigation | yes | yes | 2/2 | 22 | 60 s | $0.03 |  |
| 22-deep-links | navigation | yes | yes | 3/3 | 18 | 38 s | $0.02 |  |
| 23-back-to-start | navigation | yes | yes | 2/2 | 30 | 64 s | $0.01 |  |
| 24-stored-notes | offline storage | yes | yes | 3/3 | 32 | 69 s | $0.02 |  |
| 25-expenses-db | offline storage | yes | yes | 3/3 | 19 | 49 s | $0.02 |  |
| 26-offline-queue | offline storage | yes | yes | 1/1 | 27 | 144 s | $0.04 |  |
| 27-cached-prices | offline storage | yes | yes | 2/2 | 25 | 77 s | $0.03 |  |
| 28-saved-preferences | offline storage | yes | yes | 2/2 | 35 | 60 s | $0.03 |  |
| 29-favourites | offline storage | yes | yes | 3/3 | 24 | 70 s | $0.03 |  |
| 30-expand-answer | animation | yes | yes | 2/2 | 42 | 101 s | $0.02 |  |
| 31-like-bounce | animation | yes | yes | 2/2 | 32 | 91 s | $0.03 |  |
| 32-swipe-cards | animation | yes | yes | 2/2 | 25 | 85 s | $0.03 |  |
| 33-progress-ring | animation | yes | yes | 3/3 | 19 | 44 s | $0.02 |  |
| 34-tic-tac-toe | game | no | yes | 2/2 | 40 | 106 s | $0.04 | first: E0202 |
| 35-catch-game | game | no | yes | 5/5 | 37 | 138 s | $0.05 | first: E0202 |
| 36-quiz | game | yes | yes | 2/2 | 24 | 59 s | $0.02 |  |
| 37-fix-other-syntax | fix from compiler error | yes | yes | 1/1 | 9 | 17 s | $0.00 |  |
| 38-fix-async-errors | fix from compiler error | yes | yes | 2/2 | 26 | 72 s | $0.02 |  |
| 39-fix-optionals | fix from compiler error | yes | yes | 1/1 | 17 | 30 s | $0.01 |  |
| 40-fix-new-enum-case | fix from compiler error | yes | yes | 1/1 | 17 | 27 s | $0.01 |  |
| 41-fix-state-in-view | fix from compiler error | yes | yes | 1/1 | 13 | 18 s | $0.00 |  |
| 42-fix-imports | fix from compiler error | no | yes | 1/1 | 19 | 25 s | $0.01 | first: E0603 |
| 43-todos-clear-done | add a feature | yes | yes | 2/2 | 24 | 61 s | $0.02 |  |
| 44-spending-filter | add a feature | no | yes | 2/2 | 26 | 71 s | $0.03 | first: E0204 |
| 45-edit-person | add a feature | yes | yes | 2/2 | 42 | 83 s | $0.04 |  |
| 46-headline-states | add a feature | no | yes | 3/3 | 29 | 84 s | $0.02 | first: E0205 |
| 47-translate-shop | localization | yes | yes | 3/3 | 21 | 42 s | $0.01 |  |
| 48-plural-inbox | localization | yes | yes | 2/2 | 27 | 62 s | $0.02 |  |
| 49-accessible-player | accessibility | yes | yes | 2/2 | 25 | 49 s | $0.01 |  |
| 50-accessible-form | accessibility | yes | yes | 2/2 | 38 | 110 s | $0.03 |  |

`*`: the agent never ran the compiler after editing, so its first attempt is its final answer.
