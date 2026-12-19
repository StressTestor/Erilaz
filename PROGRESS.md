# PROGRESS.md

Updated at the end of every round. The evidence table is the record of `GOAL.md`
section 9: each item with the command that proves it and the result of the last run.
Nothing in this file is claimed from memory; every line comes from a command that was
run and its output recorded.

## Status

| | |
|---|---|
| Stage of the build order (brief 7.2) | 2 of 9 done: lexer, parser. The formatter is next. |
| `scripts/verify.sh` | not written yet |
| Commits | `d743cae` documents; `51227bf` lexer; the parser is this round's commit (its hash is recorded in the next round) |
| Blocked | nothing (`DECISIONS.md`, "Blocked") |

Build order and where each stage stands:

| # | Stage | State | Commit |
|---|---|---|---|
| 0 | `SPEC.md`, `DECISIONS.md` first, before any implementation | done | `d743cae` |
| 1 | Lexer (`erilaz-core`, `erilaz-lexer`) | done | `51227bf` |
| 2 | Parser (`erilaz-syntax`), and the stack the pipeline runs on (`erilaz-core::host`) | done | this round |
| 3 | Formatter | not started | |
| 4 | Type checker | not started | |
| 5 | Interpreter | not started | |
| 6 | Standard library and I/O | not started | |
| 7 | REPL | not started | |
| 8 | Examples | not started | |
| 9 | Docs, `scripts/verify.sh` | not started | |

Crates that exist: `erilaz-core` (alphabet and keyword table, limits, spans,
diagnostics, the thread with the stack of the host), `erilaz-lexer` and `erilaz-syntax`.
No other crate compiles yet.

## Evidence for GOAL.md section 9

Each row names the command that will prove it. A row is only marked **proven**
after the command was run in a clean state and its output recorded here.

| # | Item | Proving command | Result |
|---|---|---|---|
| 1 | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` pass | `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --workspace` | not proven: only 3 of the planned crates exist. On those three, in this round: `cargo fmt --all -- --check` exit 0; `cargo clippy -p erilaz-core -p erilaz-lexer -p erilaz-syntax --all-targets -- -D warnings` exit 0; `cargo test -p erilaz-core -p erilaz-lexer -p erilaz-syntax` 23, 29 and 31 passed, 0 failed, in a debug build and again in release |
| 2 | Every example runs and matches its expected output, including the expected failure of the denied file read | `cargo test -p erilaz --test examples` and the explicit loop in `scripts/verify.sh` (step "examples") | not proven |
| 3 | For every example the rune form and the ASCII twin parse to the same AST | `cargo test -p erilaz --test examples -- same_ast` | not proven: no example exists yet. What the item rests on is tested today: `cargo test -p erilaz-syntax --test parser_tests rune_form_and_ascii_form_parse_to_the_same_tree` passes on a sample program, and `every_keyword_parses_as_rune_and_as_alias` on each of the 15 keywords |
| 4 | Formatter properties hold under generated input | `cargo test -p erilaz --test fmt_properties` | not proven |
| 5 | The type checker rejects a suite of ill-typed programs with the expected diagnostics, and none of them executes | `cargo test -p erilaz --test ill_typed` | not proven |
| 6 | Robustness: random bytes, invalid UTF-8, nesting far past the limits never panic or abort | `cargo test -p erilaz --test robustness` | not proven. The lexer's and the parser's share is covered today: 20,000 random byte strings in `crates/erilaz-lexer/tests/lexer_tests.rs` and 30,000 random token streams in `crates/erilaz-syntax/tests/parser_tests.rs` give a result or a diagnostic; `nesting_is_limited_exactly` in the same file gives E1002 at exactly one level past the limit, and at eight times past it, for each of the 13 ways the parser recurses, on a thread with a quarter of the stack of the host |
| 7 | Privilege: no access without a grant; traversal and symlink escapes are denied | `cargo test -p erilaz --test privilege` | not proven |
| 8 | No `unsafe`, `todo!` or `unimplemented!` in the tree; every crate forbids unsafe code | `cargo test -p erilaz --test tree_audit` | not proven. The three existing crates carry `#![forbid(unsafe_code)]`; the audit test does not exist yet |
| 9 | `SPEC.md` matches the implementation; the keyword table is tested against the code | `cargo test -p erilaz --test spec_tables` | not proven. The lexer tests check every keyword against the table in the code; the parser tests check the nesting limit at the depth the spec states; the spec-versus-code table test does not exist yet |
| 10 | `PROGRESS.md` lists each item above with the command that proves it | `cargo test -p erilaz --test progress_commands` | not proven: this table lists them; the test does not exist yet |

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
* Commit `51227bf`.

### Round 3, 2026-12-18: parser

* Re-read `GOAL.md`. Built `erilaz-syntax` (the syntax tree and the hand-written
  recursive descent parser for the grammar of `SPEC.md` section 4) and, in
  `erilaz-core`, the thread the pipeline runs on.
* **A real robustness bug, found by a test and fixed.** 400 nested brackets aborted
  the test process with a stack overflow although the nesting limit is 256. Two causes.
  * The limit was only sound on a stack large enough for it. In a debug build the parser
    needs 6 MiB at the limit (measured: 6 MiB fits, 5 MiB overflows, for each way it
    recurses). `erilaz_core::host::with_host_stack` now runs the pipeline on a thread
    with the 64 MiB the spec names, falling back to half and a quarter if the system
    refuses it, and the entry points that take source use it. The test
    `nesting_is_limited_exactly` proves the limit on a quarter of that stack.
  * A flat chain `1 + 1 + 1 + …` was parsed without recursing but built a tree as deep
    as the chain, and dropping that tree recursed. Every link of a chain of operators,
    calls, indexes or fields now counts as a level.
  * The rule of the limit is now exact and written down: one level per expression,
    pattern and type, and per link of a chain. Every construct is tested at N levels
    accepted and N+1 refused.
* **A gap in the spec, closed.** The EBNF listed a map literal and a block as
  expressions without saying which one `{ … }` is. The rule is in `SPEC.md` section 4:
  `{ }` is an empty map; otherwise the first item decides, with no lookahead.
* **Parser bugs that came out the first time the suite ran to the end** (the abort had
  hidden them): the closing `)` of an enum payload was never consumed; a closure could
  not be the first argument of a call; `(\x) = 1` was accepted as an assignment; an
  `ehwaz isaz …` chain was not counted towards the limit; the equality of a chunk
  compared byte spans, so the rune form and the alias form of one program compared
  unequal; every `isaz`, `mannaz`, `raido` and closure had two node ids. All fixed.
* The lexer now marks a block comment that is never closed as incomplete, so that the
  REPL will read on. A string or an escape is not marked: neither can continue on the
  next line.
* **My own test slips**, each corrected without weakening a check: bare `some`, `sqrt`,
  `println`; `\c` (`c` is not an escape key); three assertions that contradicted the
  spec's own rule that a statement may not start with `{`. Two tests were made
  stricter: `ehwaz` followed by a bare name is now asserted to be an error, and a map
  literal at the start of a statement too.
* `DECISIONS.md`: the Owner review table now says which of the twelve default decisions
  are built and which are not yet. It had marked all twelve "implemented", which was
  ahead of the tree.
* Evidence, run in this round after the last change:
  * `cargo fmt --all -- --check`: exit 0.
  * `cargo clippy -p erilaz-core -p erilaz-lexer -p erilaz-syntax --all-targets -- -D warnings`: exit 0.
  * `cargo test -p erilaz-core -p erilaz-lexer -p erilaz-syntax`: `erilaz-core` 23 passed,
    `erilaz-lexer` 29 passed, `erilaz-syntax` 31 passed, 0 failed. The same three in
    release (`cargo test --release`): 23, 29, 31 passed.
* Left for the owner to decide: `crates/erilaz-lexer/examples/scratch.rs`, a throwaway
  debugging program that is not committed and not part of any crate target.
* To do in the robustness stage, noted so it is not lost: measure the memory a source of
  `max_source_bytes` needs as tokens and as a tree (the token struct is larger than it
  needs to be), and measure the whole pipeline's stack at the limits.

### Next

1. Stage 3, the formatter (`erilaz-fmt`): the walk of the tree in step with the tokens,
   the rune-form width rule, and the property tests under generated input.
2. Then checker, interpreter, standard library and I/O, REPL, examples, docs, in the
   order of brief 7.2, committing after each stage.
