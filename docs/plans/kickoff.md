# Kickoff prompt for a terminal agent

Paste the block below into Claude Code (or another coding agent) started inside this folder.

---

```
You're starting work on Twila, a new programming language and framework for native mobile apps and games.

1. Read README.md, AGENTS.md, then every file in docs/ (01 → 09) and examples/.
2. We're in Phase 0 of docs/07-roadmap.md. In this session, do ONLY these Phase 0 engineering tasks:
   a. Check the toolchain and report versions: rustc, cargo, rustup targets, Java/JDK,
      Android SDK + NDK (ANDROID_HOME / ANDROID_NDK_HOME), Xcode (xcodebuild -version).
      Don't install anything without asking.
   b. git init, then commit the plan as it is ("docs: initial plan").
   c. Scaffold the Cargo workspace from docs/03-architecture.md §7: every crate listed, each
      compiling as an empty lib (twila-cli as a bin that prints its version). Edition 2024.
   d. GitHub Actions CI: cargo fmt --check, clippy -D warnings, cargo test, on ubuntu + macos.
   e. A `twila doctor` command that checks the tools from step (a) and prints a clear
      ✓/✗ list with a fix hint for each ✗, written in the error style of docs/04 §1–2.
   f. Draft docs/spec/grammar.md (EBNF) that covers every construct used in examples/*.twl.
      List anything in the examples that the grammar can't express or that looks
      ambiguous, under "Questions for Kwamina" at the end of the file.
3. Don't decide the open questions in docs/02-language.md §17. Use "Twila", `.twl` and `twila`
   as placeholder names until told otherwise.
4. Commit after each step with a clear message. Tick the matching checkboxes in docs/07-roadmap.md.
5. Stop when (a)–(f) are done. Summarize what you did, what failed and the questions you have.
   Don't start Phase 1 (the lexer/parser) until I've reviewed the grammar.
```
