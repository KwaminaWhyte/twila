# Agent evals

Can an AI agent build a working Twila app from a plain request, with nothing but the project `twila new` makes? This suite measures it, the same way every time, so a change to the compiler, its errors or `twila docs --llm` shows up as a number. See [docs/05-ai-native.md §7](../docs/05-ai-native.md#7-measuring-it-the-agent-eval-suite) for the targets and the latest scores, and `results/` for every run.

## Run it

```sh
scripts/eval.sh --model claude-haiku-5-5                  # all 50 Twila tasks, 4 at a time
scripts/eval.sh --model claude-sonnet-5-5 --tasks 01,07,30-34 --jobs 6
scripts/eval.sh --reference                               # grade the reference answers: all must pass
scripts/eval.sh --untouched                               # grade the starting projects: all must fail
scripts/eval.sh --framework rn --model claude-haiku-5-5   # React Native (Expo); needs node and npx
scripts/eval.sh --framework flutter --model ...           # Flutter; needs flutter
scripts/eval.sh --summarize evals/results/raw/<run>       # rewrite a run's report
scripts/eval.sh --regrade --label <run> --tasks 34        # grade a run's kept apps again, after a grader fix
```

Other options: `--effort`, `--timeout` (seconds per task, 1200), `--budget` (dollars per task, 3), `--twila` (default `target/release/twila`), `--keep` (keep each temp project), `--label`. It needs Python 3 (standard library only) and the `claude` CLI, signed in.

A run writes `results/<date>-<model>.md` (the table) and `results/raw/<date>-<model>/`: one JSON file per task (the agent's turns, cost, tokens, every `twila` call, the first compile errors, the grader's output) and a copy of the `app/` the agent left.

## What happens for each task

1. **A fresh project**, in a temp folder outside this repo: `twila new`, then the task's `starter/twila/` files on top (an app to change, a broken file, canned server answers in `mocks/`).
2. **The agent** is `claude -p` in that folder, with the model you pick. It gets the task's `prompt.md`, a short note that it's working alone (`frameworks/twila/suffix.md`), and the project's `AGENTS.md`, which sends it to `twila docs --llm`. Nothing else: no user or machine settings (`--safe-mode`), file tools only inside the project (`--restricted`), and the shell only for `twila` (`Bash(twila:*)`). It can't read this repo, the examples or the website. Its system prompt says so up front (one command per call, read files with Read), as a user's own settings would: without that note the agent spent its turns on refused `cat` and `&&` commands and gave up.
3. **Every `twila` call is logged.** `twila` on the agent's PATH is `harness/wrap.py`, which runs the real one and, whenever the sources changed since the last call, checks them quietly too. So the runner knows whether the code the agent first tried to build compiled, whatever command it ran.
4. **Grading**, after the agent stops:
   - `twila check` on what it left.
   - The task's `grader.twl` tests (named `eval: ...`) are put in the app as `app/eval_grader.twl`, importing the screens the task named from wherever the agent declared them (made `pub` if they weren't), and run with `twila test --filter`. Some tasks run a second group with other mocks (`runs` in `task.json`), such as a server that fails.
   - `source` checks in `task.json`, for what a headless test can't see: that notes are `stored`, that a change is animated, that the app registers its link scheme.

## What's recorded

| Field | Meaning |
|---|---|
| First try | The sources at the agent's first `twila` call after editing compiled. If it never ran `twila` after editing, its final answer counts (marked `*`). |
| Compiles | `twila check` passes on what it left. |
| Grader | Grader tests and source checks passed, of the total. A task is **done** when it compiles and all pass. |
| Fix loop | Failed compile checks before the first one that passed. |
| Turns, time, cost, tokens | From `claude -p --output-format json`, and the wall clock. |

## The 50 tasks

| # | Category | Tasks |
|---|---|---|
| 01-05 | New screens | tip calculator, profile with follow, settings switches, onboarding pages, quantity stepper |
| 06-10 | Forms with validation | sign-up, sign-in against an API, delivery address, PIN in secure storage, feedback that posts |
| 11-17 | Lists from an API | loading and error states, search, Load more paging, pull to refresh, list to detail, posting a comment, a failing request |
| 18-23 | Navigation | tab bar, contacts and a call, a sheet that hands back a value, a wizard, links that open the app, back to the start of a flow |
| 24-29 | Offline storage | stored notes, a local database, writes queued offline, cached prices, saved preferences, favourites |
| 30-33 | Animation | an expanding answer, a bouncing like, swipe cards, a filling progress ring |
| 34-36 | Games | tic-tac-toe, a canvas arcade game, a quiz |
| 37-42 | Fix a compiler error | another framework's habits, a call missing `await` and `try`, optionals, a new enum case, state changed in a view, imports |
| 43-46 | Add a feature to a small app | to-do count and Clear done, filters and sorting, an edit screen, loading/error/empty states |
| 47-48 | Localization | French and Spanish, plurals |
| 49-50 | Accessibility | an icon-only music player, a form read with its errors |

Each task folder has `task.json` (title, category, the names the grader needs, extra test runs and source checks), `prompt.md`, `grader.twl`, and where needed `starter/twila/`, `grader/*.mocks.json` and `reference/twila/` (a known good answer). The fix tasks also have `intent.md`; `harness/fix_prompts.py` writes their `prompt.md` with the real `twila check` output, so run it again when an error message changes.

## React Native and Flutter

`prompt.md` is written without Twila words, so the same request goes to any framework; only the short suffix in `frameworks/<name>/suffix.md` changes. The runner makes the project (`npx create-expo-app --template blank-typescript`, or `flutter create`), lets the agent use `npx`/`npm` or `flutter`/`dart`, and records the same fields.

| Framework | Graded by | First try from |
|---|---|---|
| Twila | `twila check`, the grader's driver tests, source checks | the wrapped `twila` |
| React Native (Expo) | `npx tsc --noEmit` (compiles), `npx expo lint` (recorded, not scored) | the wrapped `npx`, checking with `tsc` |
| Flutter | `flutter analyze`, errors only (hints, warnings and deprecations compile) | the wrapped `flutter`, checking the same way |

Behaviour isn't graded for React Native or Flutter yet: writing Detox or `flutter_test` graders for 50 tasks is real work, and compiles-or-not is the cheap half. The 12 tasks that start from Twila code (37-47 and 49, the fix, add-a-feature, translation and player tasks) are Twila-only (`frameworks` in `task.json`) and are skipped elsewhere until they get starters in those languages. Both ran for the first time on 22 Dec 2026, 38 tasks each (`results/2026-12-22-rn-*`, `results/2026-12-22-flutter-*`). Their "fully done" only says the code compiles, so don't set it beside Twila's.

## Adding a task

Copy a folder, number it, write the request as a developer would (exact names and words in quotes, since the grader taps and reads them), write `grader.twl` and a `reference/twila/`, then check both ways: `scripts/eval.sh --reference --tasks NN` must pass and `scripts/eval.sh --untouched --tasks NN` must fail.
