# PROGRESS.md

Updated at the end of every round. The evidence table is the record of `GOAL.md`
section 9: each item with the command that proves it and the result of the last run.
Nothing in this file is claimed from memory; every line comes from a command that was
run and its output recorded.

## Status

| | |
|---|---|
| Stage of the build order (brief 7.2) | 2 of 9 done and committed. The formatter is built and not closed. The 6 defects of the first search of 1,000,000 are fixed; the fix brought in a defect that the second search found on 4 programs; that one is fixed too. The search has not been run to its end on the tree of this round's last commit: the stage closes when it has passed. The type checker comes after that; its spec is written (round 5). |
| `scripts/verify.sh` | not written yet |
| Commits | `d743cae` documents; `51227bf` lexer; `e7e7aa1` parser; `b4b4fab` the work-in-progress snapshot of the formatter (round 4). Round 5: `cd1532c` the six defects; `5af09a6` and `026c6e4` the mutation script and the tests it showed missing; `00fbc25` and `f26a7d6` the amendments of the brief; `3b7f6db` the rule on invisible characters; `659f639` the spec of the type surface; and the commit that carries this file, the defect the second search found |
| Home of the source | `https://github.com/StressTestor/Erilaz`, public. The owner made it the home of the source on 2026-12-19; every commit is pushed there |
| Blocked | nothing (`DECISIONS.md`, "Blocked") |

Build order and where each stage stands:

| # | Stage | State | Commit |
|---|---|---|---|
| 0 | `SPEC.md`, `DECISIONS.md` first, before any implementation | done | `d743cae` |
| 1 | Lexer (`erilaz-core`, `erilaz-lexer`) | done | `51227bf` |
| 2 | Parser (`erilaz-syntax`), and the stack the pipeline runs on (`erilaz-core::host`) | done | `e7e7aa1` |
| 3 | Formatter (`erilaz-fmt`) | built, not closed: the 10 programs two searches failed on pass, and the search of 1,000,000 has not yet run to its end on the tree that fixes them | `b4b4fab`, `cd1532c`, round 5 |
| 4 | Type checker | not started; `SPEC.md` is written for it, with the types and the library of amendments 4 to 6 (`659f639`) | |
| 5 | Interpreter | not started | |
| 6 | Standard library and I/O | not started | |
| 7 | REPL | not started | |
| 8 | Examples | not started | |
| 9 | Docs, `scripts/verify.sh` | not started | |

Crates that exist: `erilaz-core` (alphabet and keyword table, limits, spans,
diagnostics, the thread with the stack of the host, the generator of random tests),
`erilaz-lexer`, `erilaz-syntax` and `erilaz-fmt`. No other crate compiles yet.

## Evidence for GOAL.md section 9

Each row names the command that will prove it. A row is only marked **proven**
after the command was run in a clean state and its output recorded here.

| # | Item | Proving command | Result |
|---|---|---|---|
| 1 | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` pass | `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --workspace` | not proven: only 4 of the planned crates exist. On those four, in round 5, after the last change: `cargo fmt --all -- --check` exit 0; `cargo clippy -p erilaz-core -p erilaz-lexer -p erilaz-syntax -p erilaz-fmt --all-targets -- -D warnings` exit 0; `cargo test -p erilaz-core -p erilaz-lexer -p erilaz-syntax -p erilaz-fmt` 31, 40 (27 unit, 1, 6 and 6), 36 and 33 passed, 0 failed, in a debug build and the same again in release |
| 2 | Every example runs and matches its expected output, including the expected failure of the denied file read | `cargo test -p erilaz --test examples` and the explicit loop in `scripts/verify.sh` (step "examples") | not proven |
| 3 | For every example the rune form and the ASCII twin parse to the same AST | `cargo test -p erilaz --test examples -- same_ast` | not proven: no example exists yet. What the item rests on is tested today: `cargo test -p erilaz-syntax --test parser_tests rune_form_and_ascii_form_parse_to_the_same_tree` passes on a sample program, `every_keyword_parses_as_rune_and_as_alias` on each of the 15 keywords, and `cargo test -p erilaz-fmt --test fmt_tests the_rune_form_is_the_same_file_spelled_in_runes` checks for 206 programs that the rune form and the ASCII form format to the same text, each into the other |
| 4 | Formatter properties hold under generated input | `cargo test -p erilaz --test fmt_properties` | not proven: the command is not written. The properties are tested today in `crates/erilaz-fmt`: `cargo test -p erilaz-fmt --test fmt_props` (idempotence in both spellings, ASCII then runes and runes then ASCII, string and comment bytes and tokens unchanged, on 2,000 generated programs in each spelling), `--test fmt_comments` (a comment in every place it can stand around the line breaks of a chain, in every context), `--test fmt_tests` (206 fixed programs, 19 hand-written rune goldens, and the layout promise of `SPEC.md` section 16 on every output). The round trip through the command itself (`erilaz fmt --ascii`, then `erilaz fmt`) waits for the CLI of stage 9. **The deeper search has not passed yet**, so the properties are not shown to hold under all generated input. `ERILAZ_FMT_SEEDS=1000000 cargo test --release -p erilaz-fmt --test fmt_props` failed in round 4 on 6 programs (seeds 422853, 706821, 720955, 758717, 907381 and 634207), and in round 5, on the fix of those six (`cd1532c`), on 4 more (seeds 78632, 215618, 284548 and 295082), after 1,945 s and before it had searched a third of the million. All ten pass on the tree of round 5 (`the_programs_a_deeper_search_failed_on_keep_every_property`), and so do 20,000 generated programs in release (107 s). The search of 1,000,000 on that tree is the next command to run, and is not claimed |
| 5 | The type checker rejects a suite of ill-typed programs with the expected diagnostics, and none of them executes | `cargo test -p erilaz --test ill_typed` | not proven |
| 6 | Robustness: random bytes, invalid UTF-8, nesting far past the limits never panic or abort | `cargo test -p erilaz --test robustness` | not proven. The lexer's, the parser's and the formatter's share is covered today: 20,000 random byte strings in `crates/erilaz-lexer/tests/lexer_tests.rs` and 30,000 random token streams in `crates/erilaz-syntax/tests/parser_tests.rs` give a result or a diagnostic; `nesting_is_limited_exactly` in the same file gives E1002 at exactly one level past the limit, and at eight times past it, for each of the 13 ways the parser recurses, on a thread with a quarter of the stack of the host; `the_formatter_never_panics_on_random_bytes` and `a_file_at_the_nesting_limit_is_formatted_on_the_stack_of_the_host` in `crates/erilaz-fmt/tests/fmt_props.rs` do the same for the formatter |
| 7 | Privilege: no access without a grant; traversal and symlink escapes are denied | `cargo test -p erilaz --test privilege` | not proven |
| 8 | No `unsafe`, `todo!` or `unimplemented!` in the tree; every crate forbids unsafe code | `cargo test -p erilaz --test tree_audit` | not proven. The four existing crates carry `#![forbid(unsafe_code)]`; the audit test does not exist yet |
| 9 | `SPEC.md` matches the implementation; the keyword table is tested against the code | `cargo test -p erilaz --test spec_tables` | not proven. The lexer tests check every keyword against the table in the code; the parser tests check the nesting limit at the depth the spec states; every rune and every digit rune is tested against the code point the brief names (`cargo test -p erilaz-core`); the layout promise of `SPEC.md` section 16 is checked against the formatter's output on every fixed and generated program; the spec-versus-code table test does not exist yet |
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
  debugging program that is not committed. (See the correction in round 4.)
* To do in the robustness stage, noted so it is not lost: measure the memory a source of
  `max_source_bytes` needs as tokens and as a tree (the token struct is larger than it
  needs to be), and measure the whole pipeline's stack at the limits.

### Round 4, 2026-12-19: formatter

* Re-read `GOAL.md`. Built `erilaz-fmt` and, in `erilaz-core`, the generator of random
  tests.
* How it is built: the walk of the syntax tree in step with the tokens, so that strings,
  comments and the digits of literals are copied byte for byte; a document of groups
  that are tried on one line and broken whole; the layout decided from the document
  alone, so that one file always formats to one text; the width measured in the rune form
  in both modes, so that `fmt --ascii` then `fmt` gives the canonical file. The rules are
  in `SPEC.md` section 16 and in `DECISIONS.md`.
* **A real bug in the alphabet, found by the golden tests.** `sowilo` was U+16B8 in the
  code and in the glyph column of the spec's table; the brief names U+16CA. The two
  glyphs look alike in a font, and my hand-written tests had passed one for the other.
  Fixed in both places. A test now pins each of the 24 runes and each of the 16 digit
  runes to the code point the brief names, written out by number.
* **Formatter defects, each found by a test and fixed** (the seed of the generated
  program that showed it is in brackets):
  * The operand after an operator that has a comment was broken with the operator's
    line in one form of the comment and not in the other [23, 70, 90, 271]. It is now a
    lead of its own, measured from the line the comment leaves.
  * The value of a map entry never went below its key, although the line was too long
    [30272, 57614].
  * A comment that opened the line of a value sent the value to the line below although
    both fit [49846]. Only a comment that ends its line does so now.
  * The comments before the `)` of a dropped pair of parentheses drifted to the end of
    the whole statement. The parser now records, for each such pair, the expression it
    wraps.
  * The measurement skipped the gap before a comment that is moved below a value, so a
    line was decided on a column that is never written. A unit test showed it: its
    expectation was right and the code wrong.
  * Seen in the output of probe programs and fixed: a space before a closing bracket
    after a comment; two statements on one line after a trailing comment; an opening
    comment at the indentation of `=` instead of the value's; a comment after an
    operator moved below although it fit on the line.
* **Not every example of the spec was a program.** Found while reading the spec for the
  next stage. The example block of section 6.2 had a stray line and a copy of itself,
  left behind by this round's respelling of `struct` and `enum`, comments in a syntax
  Erilaz does not have (`(* *)`), and bare Latin names (`x`, `y`), which the language
  rejects. The example of section 8 had them too (`n`, `k`), and so did the examples of
  closures and loops. About eighty built-in names stood bare in prose (`none`,
  `some(1)`, `json_get`) where section 11 writes `\none`. All corrected in `SPEC.md` and
  `DECISIONS.md`. The two fenced examples and six inline ones are fixed tests of the
  formatter now, so each is proven to parse and to format to the same text in runes.
* Clippy ran on the formatter for the first time: 13 findings in the library and 2 in
  test support, all fixed in the code and none waived. The largest: `Rng::below` takes
  its divisor as `NonZeroU64`, so that no remainder in it can fail; two index steps
  under a guard became `checked_sub`; the loops that pad a line before a comment count a
  range instead of adding.
* Four pointers of `DECISIONS.md` named code that does not exist (`printer.rs::group`,
  "Printer trivia", "`printer.rs` column tracking", a `fmt.rs` that is not built); they
  name what exists now.
* **My own test slips**, each corrected without weakening a check: hand-written rune
  goldens that were wrong (`\xx` is two runes; an enum body gains a trailing comma; a
  REPL entry had a `;`); unit-test expectations one column off.
* For probes during the round a scratch test file,
  `crates/erilaz-fmt/tests/zz_scratch.rs`, was created inside the repository and removed
  again, several times. It is not in the tree.
* **The deeper search failed, so this stage is not closed.** The suite of 2,000
  programs passed in both builds, and so had a search of 60,000. A search of 1,000,000
  (`ERILAZ_FMT_SEEDS=1000000`, in release, 713 s) failed on 6 seeds: 422853, 706821,
  720955, 758717 and 907381 format differently on the second pass, and 634207 writes a
  line of 101 columns. One program in about 170,000 was formatted twice in two ways.
  Each is a defect of the formatter to find, fix and pin with a fixed test before the
  stage is closed.
* Evidence, run in this round after the last change:
  * `cargo fmt --all -- --check`: exit 0.
  * `cargo clippy -p erilaz-core -p erilaz-lexer -p erilaz-syntax -p erilaz-fmt --all-targets -- -D warnings`: exit 0.
  * `cargo test -p erilaz-core -p erilaz-lexer -p erilaz-syntax -p erilaz-fmt`:
    `erilaz-core` 27 passed, `erilaz-fmt` 21 (unit), 1 (`fmt_comments`), 5 (`fmt_props`)
    and 6 (`fmt_tests`) passed, `erilaz-lexer` 29 passed, `erilaz-syntax` 33 passed,
    0 failed. The same in release (`cargo test --release`): 27, 33, 29, 33 passed.
* **The source has a home.** At the end of the round the owner made
  `https://github.com/StressTestor/Erilaz` the home of the source and asked for
  everything to be put there. The tree was therefore committed, as a work-in-progress
  snapshot of this stage (the six defects above are open), and pushed. That commit
  was not preceded by a new run of the evidence above: it is the same tree. Left out
  of it, both untracked: `crates/erilaz-lexer/examples/scratch.rs`, whose origin is
  unknown, and `.video_agent/`.
* **Correction to round 3.** `crates/erilaz-lexer/examples/scratch.rs` is not outside
  every crate target: Cargo finds any file in `examples/` and builds it as an example
  of the lexer crate, so `cargo test -p erilaz-lexer` compiles it and clippy lints it.
  It passes both today. It is still not committed, and it is still the owner's to keep
  or delete. Formatting in this round was run for the three packages that changed, and
  the file's hash was the same before and after.
* To do, carried forward:
  * Stage 4: type-check every remaining inline example of `SPEC.md` with the checker,
    and test the table of the standard library (section 11) against the code.
  * Stage 9: the command `erilaz fmt [--check] [--ascii]`, and the round trip through it.
  * The robustness stage: the memory and the stack measurements noted in round 3.

### Round 5, 2026-12-19: the defects of the search, the brief amended, nothing invisible

The build changed hands in this round: the owner gave it to Hermes Agent, which took the
tree from `b4b4fab`.

* Re-read `GOAL.md`. Built a harness outside the repository that replays a seed and
  shows the passes side by side, and cut each failing program down.
* **The six defects of the first search were two.** Five programs (seeds 422853, 706821,
  720955, 758717, 907381) were formatted twice in two ways for one cause: the code of a
  line was exactly 100 columns, a comment followed in the middle of the line, and the
  measurement charged the line for the space before the comment. The sixth (634207, a
  line of 101 columns) showed a wider hole: a chain was measured up to its first line
  break only, so a chain whose first operand breaks kept every later operator on one
  line at any length; three lines of source gave a line of 123 columns. Fixed in
  `fits`, commit `cd1532c`, with two unit tests, eight fixed programs and the six seeds,
  each seen failing first.
* **That fix brought in a defect, and the second search found it.**
  `ERILAZ_FMT_SEEDS=1000000 cargo test --release -p erilaz-fmt --test fmt_props` on
  `cd1532c` failed after 1,945 s on seeds 78632, 215618, 284548 and 295082: formatting
  the canonical file again changed it. All four pass on `b4b4fab`, replayed there, so the
  defect is of this round. The cause: where the measurement of a chain now goes on below
  a line, the comment that ends that line was counted, since only the gap before a
  comment can tell that it ends the line. The chain broke for a comment no break of it
  could move, and on the next formatting, with the comment on a line of its own, it did
  not. Fixed in `fits` (`comment_ends_the_line`), with two unit tests that hold the two
  shapes of such a comment side by side, two fixed programs (206 now) and the four
  seeds. One of the fixed programs was formatted wrongly, though the same twice, on
  `cd1532c`.
* **The second search searched under a third of what it was asked, and said so nowhere.**
  It ran on four threads, and a thread ended at its first failure: after the fourth
  failure, at seed 295082, nothing was left running. `in_parallel` now keeps a failing
  case, goes on, and names every one at the end, up to 64. Whether the first search, of
  round 4, reached its end depends on the number of threads it ran on, which round 4 did
  not record: with seven or more it did, and the four seeds of this round pass on its
  tree.
* **Claimed too early, corrected.** After `cd1532c` the six seeds, the suite and 20,000
  generated programs passed, and the fix was reported to the owner as done, with the
  search still running. Four failures in the first 295,000 programs are about 14 in a
  million, which is expected 0.3 times in 20,000 programs: that pass said little. The stage is not closed on a pass of 20,000 again.
* **The tests of the formatter validated by mutation, with a script that is in the tree.**
  The script of round 4 was lost with its working tree. `scripts/mutate_fmt.py` breaks
  one rule at a time in a copy of the workspace. Its first run: 31 mutations, 28 caught,
  3 survived. Two survivors were rules no test held (a piece is as wide as its
  characters, not its bytes; the last comment of a document ends its line), now tested.
  The third was aimed at a branch of `Printer::braced` that cannot run, and was aimed
  again at the code that does the work; the dead branch is still there, to be removed
  with the next change to `printer.rs`. The script had a defect of its own: a second run
  reused the build of the first run's last mutation, and its own baseline check caught
  it. Second run, on the tree of `026c6e4`: 32 of 32 caught. With the rule on invisible
  characters and this round's last fix it holds 41; the 8 of that rule were run, 8
  caught; the whole 41 have not been run together.
* **The owner amended the brief.** In the owner's words: "those rules can change if it
  makes sense to do so. obviously you can push to the repo". `GOAL.md` has a section 10
  that records each change with what the brief said before and the reason. Amendments 1
  and 2 are the owner's (commits are pushed; sections 2 and 3 may change, each change
  recorded first). Amendments 3 to 6 are the builder's, put to the owner as a list
  before they were written, and answered with "proceed.": no invisible character in
  source; the types `Bytes`, `Path` and `Sealed` with digests and encodings; printing
  that does not drive the terminal; budgets of steps and memory and a list of the grants
  a script can use. Left out, with the reason for each: capabilities as values, a
  general taint type, a sandbox of the operating system, a hostile script in the threat
  model.
* **Nothing in a source file is invisible to its reader** (amendment 3, `3b7f6db`). The
  lexer had rejected the bidirectional controls and accepted a zero-width space, tag
  characters and terminal escape sequences in strings and comments. The set that is
  rejected now is derived from the Unicode Character Database by
  `scripts/hidden_set.py`: 4,260 code points in 20 ranges, the same for versions 16.0.0
  and 17.0.0, both checked against the table of `SPEC.md` 2.10. A carriage return alone
  is an error, where round 1 took it for a line ending. The expectations of four
  existing tests changed with the rule, each named in the commit: two inputs of the test
  of strings and two of the test of unexpected characters give E0015 now, the index of
  lines no longer ends a line at a carriage return alone, and the count of codes grew.
  No input that was rejected is accepted.
* **The spec of the type surface is written before the checker** (`659f639`): sections
  6.4, 7.2, 10.4, 11, 11.1, 11.2, 13.1 and 13.2 of `SPEC.md`, and a row in
  `DECISIONS.md` for each choice. No code of it exists.
* **Corrections to what earlier rounds wrote.** `SPEC.md` 9.1 listed `\segment` outside
  its list as a runtime error while section 11 gives it a `Result`; 9.1 now agrees with
  section 11. The table of codes of 15.2 is now held to the code by a test, row by row;
  before, a test held only their number. `SPEC.md` 16 went on saying 203 fixed programs
  after `026c6e4` made them 204; it says 206 now, which is their number.
* Evidence, run in this round after the last change, on the tree this file is committed
  with:
  * `cargo fmt --all -- --check`: exit 0.
  * `cargo clippy -p erilaz-core -p erilaz-lexer -p erilaz-syntax -p erilaz-fmt --all-targets -- -D warnings`: exit 0.
  * `cargo test -p erilaz-core -p erilaz-lexer -p erilaz-syntax -p erilaz-fmt`:
    `erilaz-core` 31 passed, `erilaz-fmt` 27 (unit), 1 (`fmt_comments`), 6 (`fmt_props`)
    and 6 (`fmt_tests`) passed, `erilaz-lexer` 36 passed, `erilaz-syntax` 33 passed,
    0 failed. The same in release (`cargo test --release`): 31, 40, 36, 33 passed.
  * `ERILAZ_FMT_SEEDS=20000 cargo test --release -p erilaz-fmt --test fmt_props generated_programs`: passed, 107 s.
  * `python3 scripts/mutate_fmt.py --check`: 41 mutations, each applies exactly once.
  * `python3 scripts/hidden_set.py <ucd> --check`, for the files of Unicode 16.0.0 and of
    17.0.0: the same 20 ranges as `SPEC.md` 2.10, both times.
  * Not run on this tree: the search of 1,000,000, and the 41 mutations together.
* Still the owner's to decide: `crates/erilaz-lexer/examples/scratch.rs` and
  `.video_agent/` are not in the repository and were not in the tree this round began
  from; nothing here depends on either.

### Next

1. Close stage 3: run the search of 1,000,000 on the tree of round 5 to its end. It now
   names every seed that fails. For each: replay, cut down, fix, pin, and search again.
   Then the 41 mutations together, the evidence of the round once more, and the commit
   that closes the stage.
2. Stage 4, the type checker (`erilaz-checker`): names and scopes, types, local
   inference, patterns and exhaustiveness, each with the diagnostics of `SPEC.md`
   section 15.2; `Bytes`, `Path` and `Sealed` with their rules (6.4), the literal of a
   path (7.2), and the list of grants (13.2). Type-check every inline example of
   `SPEC.md`, and test the table of the standard library (section 11) against the code.
3. Then interpreter (with the budgets of 13.1), standard library and I/O (with the
   output rule of 11.1 and the digests, against their published vectors), REPL,
   examples, docs, in the order of brief 7.2, committing after each stage.
4. Carried forward: the command `erilaz fmt [--check] [--ascii]` and the round trip
   through it (stage 9); the memory and the stack measurements noted in round 3; the
   branch of `Printer::braced` that cannot run.
