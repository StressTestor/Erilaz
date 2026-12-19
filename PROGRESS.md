# PROGRESS.md

Updated at the end of every round. The evidence table is the record of `GOAL.md`
section 9: each item with the command that proves it and the result of the last run.
Nothing in this file is claimed from memory; every line comes from a command that was
run and its output recorded.

## Status

| | |
|---|---|
| Stage of the build order (brief 7.2) | 0 of 9: documents written; lexer not started |
| `scripts/verify.sh` | not written yet |
| Commits | see `git log --oneline` |
| Blocked | nothing (`DECISIONS.md`, "Blocked") |

Build order and where each stage stands:

| # | Stage | State | Commit |
|---|---|---|---|
| 0 | `SPEC.md`, `DECISIONS.md` first, before any implementation | written | (this commit) |
| 1 | Lexer | not started | |
| 2 | Parser | not started | |
| 3 | Formatter | not started | |
| 4 | Type checker | not started | |
| 5 | Interpreter | not started | |
| 6 | Standard library and I/O | not started | |
| 7 | REPL | not started | |
| 8 | Examples | not started | |
| 9 | Docs, `scripts/verify.sh` | not started | |

## Evidence for GOAL.md section 9

Each row names the command that will prove the item. A row is only marked **proven**
after the command was run in a clean state and its output recorded here.

| # | Item | Proving command | Result |
|---|---|---|---|
| 1 | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` pass | `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --workspace` | not proven |
| 2 | Every example runs and matches its expected output, including the expected failure of the denied file read | `cargo test -p erilaz --test examples` and the explicit loop in `scripts/verify.sh` (step "examples") | not proven |
| 3 | For every example the rune form and the ASCII twin parse to the same AST | `cargo test -p erilaz --test examples -- same_ast` | not proven |
| 4 | Formatter properties hold under generated input | `cargo test -p erilaz --test fmt_properties` | not proven |
| 5 | The type checker rejects a suite of ill-typed programs with the expected diagnostics, and none of them executes | `cargo test -p erilaz --test ill_typed` | not proven |
| 6 | Robustness: random bytes, invalid UTF-8, nesting far past the limits never panic or abort | `cargo test -p erilaz --test robustness` | not proven |
| 7 | Privilege: no access without a grant; traversal and symlink escapes are denied | `cargo test -p erilaz --test privilege` | not proven |
| 8 | No `unsafe`, `todo!` or `unimplemented!` in the tree; every crate forbids unsafe code | `cargo test -p erilaz --test tree_audit` | not proven |
| 9 | `SPEC.md` matches the implementation; the keyword table is tested against the code | `cargo test -p erilaz --test spec_tables` | not proven |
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
* Evidence: none yet. No code exists. The table above is the plan of record.

### Next

1. Stage 1, the lexer, with tests for every rule in `SPEC.md` section 2.
2. Then parser, formatter, checker, interpreter, standard library and I/O, REPL,
   examples, docs, in the order of brief 7.2, committing after each stage.
