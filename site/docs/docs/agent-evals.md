---
title: "Agent evals"
description: "50 app-building tasks an AI agent does in Twila from a plain request, graded by driver tests, with first-try compile rates per model."
lastUpdated: 1796774400000
prev: {"text":"The MCP server","link":"/docs/mcp"}
next: {"text":"Editor support","link":"/docs/editor"}
---

# Agent evals

Twila says an AI agent can build a working app in it. The agent eval suite checks that claim the same way every time: 50 requests a developer might make, handed to an agent with nothing but a fresh project, graded by tests the agent never sees. When an agent keeps tripping on the same thing, the fix goes into the compiler's messages or the reference, and the suite shows whether it helped.

## What's in it

The tasks live in [`evals/tasks/`](%GITHUB%/tree/main/evals/tasks), one folder each, written in plain words with no Twila in them, so the same request can go to React Native or Flutter:

| Tasks | What the agent builds |
| --- | --- |
| 01-05 | New screens: a tip calculator, a profile, settings switches, onboarding pages, a quantity stepper |
| 06-10 | Forms with validation, some posting to an API |
| 11-17 | Lists from an API, with loading, error and empty states, search, paging and pull to refresh |
| 18-23 | Navigation: tabs, list to detail, a sheet that hands back a value, a wizard, links into the app |
| 24-29 | Offline storage: stored state, the local database, writes queued offline, cached answers |
| 30-33 | Animation: expanding, bouncing, swipe cards, a filling ring |
| 34-36 | Games: tic-tac-toe, a canvas arcade game, a quiz |
| 37-42 | Fixing a file from a pasted `twila check` error |
| 43-46 | Adding a feature to a small existing app |
| 47-50 | Translations, plurals and screen reader support |

## How a task is graded

For each task the runner, `scripts/eval.sh`, makes a project with `twila new` in a temp folder, adds the task's starter files, and runs the agent there: the `claude` CLI in print mode, with the model you pick. The agent gets the request and the project's `AGENTS.md`, which sends it to `twila docs --llm`. It can edit files in the project and run `twila`, and nothing else: no examples, no website, no other projects.

When it stops, the runner checks the app and runs the task's hidden tests, the same [`test` blocks](/docs/tests) any Twila app has. They launch the screens the request named, tap, type and read the screen as a person would. A few things a test can't see, such as whether a list is kept on the phone, are checked in the source.

Every `twila` call the agent makes is logged, so the runner also knows whether the code it first tried to build compiled. That's the number the roadmap tracks.

```sh
scripts/eval.sh --model claude-haiku-5-5            # all 50
scripts/eval.sh --model claude-sonnet-5-5 --tasks 01,30-34
scripts/eval.sh --reference                         # the known good answers must pass
```

## Scores

Scores from 8 December 2026. "First try" means the first code the agent built compiled; "done" means it compiles and every hidden test passes.

| Run | Tasks | First try | Done | Cost a task | Time a task |
| --- | --- | --- | --- | --- | --- |
| claude-haiku-5-5, before the fixes below | 50 | 62% | 98% | $0.027 | 85 s |
| claude-haiku-5-5, after | 50 | 74% | 100% | $0.023 | 74 s |
| claude-haiku-5-5, after (again) | 50 | 68% | 100% | $0.025 | 82 s |
| claude-sonnet-5-5, after | 10 | 80% | 100% | $0.33 | 39 s |

The goal for the alpha is 90% first try. Two runs of one model differ by several points, so a change smaller than about 10 points is noise.

Every run's table and raw JSON, with the agent's code for each task, is in [`evals/results/`](%GITHUB%/tree/main/evals/results).

## What the suite has fixed so far

Each fix came from a cluster of failures in the first run:

- **A keyword as a name in a test.** `let screen = launch(Home())` was the most common first mistake. It's now one error, with a fix that renames it and every use after it, where before each line that used it failed too.
- **One mistake, one error.** A missing `use http` also said every `catch` near it wasn't needed. Now it's only the missing `use`, with its fix.
- **Words from other languages.** `var` in a screen now says to use `state`, and points at `var`, not the line before. `for _ in 0..<3` says a loop names its item. Both have fixes.
- **Names that clash.** An app called `Onboarding` with a screen `Onboarding` gets a fix that renames the app.
- **Imports.** `use "./about.twl"` says to leave off `.twl`, a misspelled `../` path gets the closest name, and two statements joined by `;` get a fix that splits the line.
- **Left-over files.** An error in a file the app no longer uses says so, so an agent deletes the sample screens instead of putting `Item` back.

The reference that `twila docs --llm` prints gained the same lessons in its common mistakes.

## React Native and Flutter

The runner can give the same requests to an agent in an Expo or Flutter project (`--framework rn`, `--framework flutter`). There it grades only whether the result compiles (`tsc --noEmit`, `flutter analyze`); behaviour tests for those are still to write. The 12 tasks that start from Twila code are Twila-only for now. Those runs haven't been done yet.
