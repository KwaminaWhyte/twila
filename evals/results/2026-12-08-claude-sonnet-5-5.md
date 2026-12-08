# Agent evals: 2026-12-08-claude-sonnet-5-5

10 tasks run, 0 skipped. Made by `scripts/eval.sh`; raw JSON per task beside this file in `raw/`.

| Metric | Result |
|---|---|
| Compiles on the first attempt | **80%** (8/10) |
| Compiles at the end | 100% (10/10) |
| Task fully done (compiles, every grader check passes) | **100%** (10/10) |
| Grader checks passed | 100% (22/22) |
| Average fix-loop iterations (failed checks before the first pass) | 0.2 |
| Average turns | 24.0 |
| Average wall time | 39 s |
| Total cost | $3.26 |

Error codes in failed first attempts: E0206 x1, E0301 x1

| Task | Category | First try | Compiles | Grader | Turns | Time | Cost | Notes |
|---|---|---|---|---|---|---|---|---|
| 01-tip-calculator | new screen | no | yes | 3/3 | 19 | 40 s | $0.33 | first: E0206 |
| 07-login-api | form | no | yes | 3/3 | 43 | 57 s | $0.38 | first: E0301 |
| 11-products-list | list from API | yes | yes | 2/2 | 29 | 51 s | $0.37 |  |
| 18-tab-bar | navigation | yes | yes | 1/1 | 18 | 32 s | $0.29 |  |
| 24-stored-notes | offline storage | yes | yes | 3/3 | 30 | 44 s | $0.36 |  |
| 30-expand-answer | animation | yes | yes | 2/2 | 12 | 20 s | $0.26 |  |
| 34-tic-tac-toe | game | yes | yes | 2/2 | 35 | 54 s | $0.38 |  |
| 38-fix-async-errors | fix from compiler error | yes | yes | 2/2 | 19 | 38 s | $0.32 |  |
| 45-edit-person | add a feature | yes | yes | 2/2 | 24 | 38 s | $0.32 |  |
| 49-accessible-player | accessibility | yes | yes | 2/2 | 11 | 18 s | $0.25 |  |

`*`: the agent never ran the compiler after editing, so its first attempt is its final answer.
