# PROGRESS.md

Updated at the end of every round. The evidence table is the record of `GOAL.md`
section 9: each item with the command that proves it and the result of the last run.
Nothing in this file is claimed from memory; every line comes from a command that was
run and its output recorded.

## Status

| | |
|---|---|
| Stage of the build order (brief 7.2) | 1 of 9 done: lexer. Parser is next. |
| `scripts/verify.sh` | not written yet |
| Commits | see `git log --oneline` |
| Blocked | nothing (`DECISIONS.md`, "Blocked") |

Build order and where each stage stands:

| # | Stage | State | Commit |
|---|---|---|---|
| 0 | `SPEC.md`, `DECISIONS.md` first, before any implementation | done | `d743cae` |
| 1 | Lexer (`erilaz-core`, `erilaz-lexer`) | done, 47 tests pass | see `git log` |
| 2 | Parser | not started | |
| 3 | Formatter | not started | |
| 4 | Type checker | not started | |
| 5 | Interpreter | not started | |
| 6 | Standard library and I/O | not started | |
| 7 | REPL | not started | |
| 8 | Examples | not started | |
| 9 | Docs, `scripts/verify.sh` | not started | |

Crates that exist: `erilaz-core` (alphabet and keyword table, limits, spans,
diagnostics) and `erilaz-lexer`. No other crate compiles yet.

## Evidence for GOAL.md section 9

Each row names the command that will prove the item. A row is only marked **proven**
after the command was run in a clean state and its output recorded here.

| # | Item | Proving command | Result |
|---|---|---|---|
| 1 | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` pass | `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --workspace` | not proven: only 2 of the planned crates exist. On those two, in this round: `cargo fmt --all -- --check` clean, strict clippy exit 0, `cargo test -p erilaz-core -p erilaz-lexer` 19 and 28 passed, 0 failed |
| 2 | Every example runs and matches its expected output, including the expected failure of the denied file read | `cargo test -p erilaz --test examples` and the explicit loop in `scripts/verify.sh` (step "examples") | not proven |
| 3 | For every example the rune form and the ASCII twin parse to the same AST | `cargo test -p erilaz --test examples -- same_ast` | not proven |
| 4 | Formatter properties hold under generated input | `cargo test -p erilaz --test fmt_properties` | not proven |
| 5 | The type checker rejects a suite of ill-typed programs with the expected diagnostics, and none of them executes | `cargo test -p erilaz --test ill_typed` | not proven |
| 6 | Robustness: random bytes, invalid UTF-8, nesting far past the limits never panic or abort | `cargo test -p erilaz --test robustness` | not proven. The lexer's share is covered today: 20,000 random byte strings in `crates/erilaz-lexer/tests/lexer_tests.rs` give a token stream or a diagnostic |
| 7 | Privilege: no access without a grant; traversal and symlink escapes are denied | `cargo test -p erilaz --test privilege` | not proven |
| 8 | No `unsafe`, `todo!` or `unimplemented!` in the tree; every crate forbids unsafe code | `cargo test -p erilaz --test tree_audit` | not proven. Both existing crates carry `#![forbid(unsafe_code)]`; the audit test does not exist yet |
| 9 | `SPEC.md` matches the implementation; the keyword table is tested against the code | `cargo test -p erilaz --test spec_tables` | not proven. The lexer tests check every keyword against the table in the code; the spec-versus-code test does not exist yet |
| 10 | `PROGRESS.md` lists each item above with the command that proves it | `cargo test -p erilaz --test progress_commands` | not proven |

## Rounds

### Round 1, 2026-12-18: design and documents

* Read `GOAL.md` in full. Designed the language and wrote `SPEC.md` (grammar, typing
  rules, evaluation semantics, standard library, limits, diagnostics) and
  `DECISIONS.md` (every open choice with a reason, Owner review, Blocked: nothing).
* Checked the design against every fixed and default decision of brief sections 2 and 3
  before writing it down. One design consequence worth knowing: the letters `c` and `v`
  are not escape keys, so no standard library name may contain them.
* Pinned the toolchain: stable Rust 1.97.1, edition 2024, no third-party dependencies.
* Commit `d743cae`.

### Round 2, 2026-12-18: lexer

* Re-read `GOAL.md`. Built `erilaz-core` and `erilaz-lexer`.
* **Correction to the first draft of the spec.** The first draft treated `fn`, `return`
  and `if` as keywords and the rune names as aliases. Brief 2.3 says the opposite: a
  keyword's ASCII form *is* its rune's name. `SPEC.md` and `DECISIONS.md` now spell
  every keyword by its alias (`gebo`, `raido`, `laukaz`, `isaz`), the EBNF uses the
  aliases as terminals, and the reading is recorded under Interpretations.
* Other findings while testing the lexer, each fixed and covered by a test: `&&` was
  lexed as one `&`; the sign of a float exponent was dropped; my own tests mixed up
  the Younger runes for D and F (`ᛘ` and `ᛦ`, not `ᛞ` and `ᛟ`).
* Evidence, run in this round after the last change:
  * `cargo fmt --all -- --check`: clean.
  * `cargo clippy -p erilaz-core -p erilaz-lexer --all-targets -- -D warnings`: exit 0.
    The crates deny `unwrap`, `expect`, `panic`, indexing and unchecked integer
    arithmetic outside tests.
  * `cargo test -p erilaz-core -p erilaz-lexer`: `erilaz-core` 19 passed, 0 failed;
    `erilaz-lexer` 28 passed, 0 failed.
* Left for the owner to decide: `crates/erilaz-lexer/examples/scratch.rs`, a throwaway
  debugging program that is not committed and not part of any crate target.

### Next

1. Stage 2, the parser (`erilaz-syntax`): the syntax tree with node ids, the grammar of
   `SPEC.md` section 4, the depth limit, and tests.
2. Then formatter, checker, interpreter, standard library and I/O, REPL, examples, docs,
   in the order of brief 7.2, committing after each stage.
