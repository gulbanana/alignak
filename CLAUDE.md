# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Alignak is a factory planner for the game Satisfactory: a native desktop app in Rust, using the [Rune](https://github.com/anomalyco/rune) GUI framework. It is a port of Akycha, a Blazor web app in the sibling directory `../akycha`.

**Status: the port is complete on macOS and untested on Windows.** `docs/port-plan.md` records each phase and lists the checks that need a Windows machine (phase 8). The documents below describe what was built and why.

## Read before working

| Document | Read it when |
| --- | --- |
| `docs/port-plan.md` | Finishing the Windows work, or for notes left by each phase |
| `docs/architecture.md` | Writing any code. Modules, types, data flow, storage |
| `docs/behaviour.md` | Building a page or domain logic. What Akycha does, screen by screen |
| `docs/rune.md` | Writing any UI. How Rune works, its traps, headless checking |
| `docs/reference/` | Building UI or storage. Target renders at desktop and phone size, the database schema, and three small programs that were run to prove the design |

The design was agreed with the user in a conversation you don't have. These documents are the whole record of it, so follow them, keep them true as the code changes, and ask the user where they leave a real choice open.

`docs/behaviour.md` is meant to replace reading Akycha. If it is silent or looks wrong, check `../akycha` (revision `eaed4637`) and correct the document.

## What we are doing

The user-facing functionality is a faithful port. The code is not: don't transliterate C# or Blazor structure.

- **Primary target:** Windows desktop.
- **macOS must work fully too.** Development and everyday testing happen on a Mac, so every feature has to run and be testable there. Keep platform-specific code to a minimum, and give anything written for one system a working equivalent on the other. Anything Windows-specific is unverified until it is run there.
- **Small UI changes are acceptable** where they better fit how Rune works. The agreed ones are listed at the end of `docs/behaviour.md`; add to that list when you make another.
- **Don't spend time on Akycha's bugs** beyond those already listed there.
- **No old data.** Nothing needs migrating from Akycha.

## Decisions

| Decision | State |
| --- | --- |
| Rune, pinned to one commit and upgraded deliberately | Agreed |
| The whole plan is held in memory; the UI never waits on storage | Agreed |
| Domain code does not depend on Rune and is tested without a UI | Agreed |
| One active text draft shared by all fields | Agreed, and proven in `docs/reference/shared_draft.rs` |
| Desktop first, with Akycha's narrow layout kept working by resizing the window | Agreed |
| Storage in one SQLite database, written in the background | Agreed. Chosen over a JSON file |
| UUIDv7 for every ID | Agreed |
| Importing parts, machines and recipes, with icons, from an installed copy of the game | Built. `docs/architecture.md` describes the game's file formats and what an import overwrites. Everything stays editable by hand |
| Phone or browser access | Not now. It would go through a server holding the canonical data. `docs/architecture.md` lists the few things done now to allow for it; build nothing more |
| Akycha's web-style pages, links, and back and forward | Kept for the port. A more desktop-native UI may follow; see the end of `docs/port-plan.md` |
| Login | Dropped. It only protected a public website |

## Commands

```sh
cargo run --release                            # open the app; debug builds draw slowly
rune dev --mode hot                            # open the app and patch in edits; docs/rune.md
cargo test
cargo clippy --all-targets
cargo run -- --list-scenes                     # headless, debug builds only
cargo test --release -- --ignored              # reads the real game, if it is on this computer
cargo run -- --scene facilities --settle --size 1180x860 --snap target/facilities.png
```

Look at the PNG after any visual change.

Version control is Jujutsu: use `jj`, not `git`.

## Rules that are easy to break

- Nothing under `src/model/` may import `rune` or `rusqlite`, touch the file system or read the clock. That includes making IDs.
- Change the plan only through `Plan::apply(Edit)`, and report every affected record in the `Changes` it returns.
- Database and file access for the plan happens only in `src/store.rs`, which may not import `rune`, and never on the UI thread once the app has started.
- Never use `INSERT OR REPLACE`: it deletes child rows.
- Headless runs and tests must never read or write the user's real plan. Release builds ignore the headless flags and open the real app on it.
- Never write to a database that failed to load, or show an empty plan in its place.
