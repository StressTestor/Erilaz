# PROGRESS.md

Updated at the end of every round. The evidence table is the record of `GOAL.md`
section 9: each item with the command that proves it and the result of the last run.
Nothing in this file is claimed from memory; every line comes from a command that was
run and its output recorded.

## Status

| | |
|---|---|
| Stage of the build order (brief 7.2) | All 9 are built. Stage 3, the formatter, has one search outstanding: see item 4 below. |
| `scripts/verify.sh` | passes on a clean checkout; its output is in round 6 |
| Home of the source | `https://github.com/StressTestor/Erilaz`, public. The owner made it the home of the source on 2026-12-19; every commit is pushed there |
| Blocked | nothing (`DECISIONS.md`, "Blocked") |

| # | Stage | State |
|---|---|---|
| 0 | `SPEC.md`, `DECISIONS.md` first, before any implementation | done, round 1 |
| 1 | Lexer (`erilaz-core`, `erilaz-lexer`) | done, round 2 |
| 2 | Parser (`erilaz-syntax`) | done, round 3 |
| 3 | Formatter (`erilaz-fmt`) | built, rounds 4 and 5; 300,000 generated programs pass; the search of 1,000,000 has not run to its end |
| 4 | Type checker (`erilaz-checker`) | done, round 6 |
| 5 | Interpreter (`erilaz-runtime`) | done, round 6 |
| 6 | Standard library and I/O (`erilaz-runtime`, `erilaz-capability`) | done, round 6 |
| 7 | REPL (`erilaz`) | done, round 6 |
| 8 | Examples | done, round 6: 12 programs, each in runes and in ASCII |
| 9 | Docs, `scripts/verify.sh` | done, round 6 |

## Evidence for GOAL.md section 9

Each row names the command that proves it. `scripts/verify.sh` runs them all, and
`scripts/verify.sh --clean` does so on a fresh clone of the last commit.

| # | Item | Proving command | Result |
|---|---|---|---|
| 1 | Format, lints and every test pass | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` | proven, round 6 |
| 2 | Every example runs and matches its expected output, including the expected failure of the denied file read | `cargo test -p erilaz --test examples`, and the step "examples run as expected" of `scripts/verify.sh` | proven, round 6: 12 programs, 24 files; `09_denied` ends with exit code 4 |
| 3 | For every example the rune form and the ASCII twin parse to the same AST | `cargo test -p erilaz --test examples -- same_ast` | proven, round 6 |
| 4 | Formatter properties hold under generated input | `cargo test -p erilaz --test fmt_properties` through the command, `cargo test -p erilaz-fmt` for the formatter itself | proven for the 2,000 generated programs in each spelling that the tests draw. A deeper search of 300,000 programs (`ERILAZ_FMT_SEEDS=300000 cargo test --release -p erilaz-fmt --test fmt_props`) ran to its end in round 6 without a failure, on the formatter of `5571335`, which has not changed since. It covers the four seeds of round 5. **The search of 1,000,000 has not been run to its end** on that formatter and is not claimed; stage 3 closes when it has passed |
| 5 | The type checker rejects a suite of ill-typed programs with the expected diagnostics, and none of them executes | `cargo test -p erilaz --test ill_typed` | proven, round 6: 44 programs, every code from E2001 to E2017, each diagnostic compared as exact text |
| 6 | Robustness: random bytes, invalid UTF-8, nesting far past the limits never panic or abort | `cargo test -p erilaz --test robustness` | proven, round 6. The test damages 20,000 programs; `ERILAZ_DAMAGE_SEEDS=400000` in release passed too, with 9,785 of them running to their end |
| 7 | Privilege: no access without a grant; traversal and symlink escapes are denied | `cargo test -p erilaz --test privilege` | proven, round 6 |
| 8 | No `unsafe`, `todo!` or `unimplemented!` in the tree; every crate forbids unsafe code | `cargo test -p erilaz --test tree_audit` | proven, round 6. The same test finds no rune outside `runes.rs`, no file access outside `erilaz-capability`, and no dependency |
| 9 | `SPEC.md` matches the implementation; the keyword table is tested against the code | `cargo test -p erilaz --test spec_tables`, `cargo test -p erilaz-core` for the codes | proven, round 6: the alphabet, the keywords, the library with its types and grants, the limits, the flags |
| 10 | `PROGRESS.md` lists each item above with the command that proves it | `cargo test -p erilaz --test progress_commands` | proven, round 6 |
| 11 | The security rules added by amendment hold | `cargo test -p erilaz --test privilege` (printing, sealed values, paths, invisible characters), `cargo test -p erilaz --test ill_typed` (a text is no path), `cargo test -p erilaz-runtime` (digests against FIPS 180-4 and RFC 4231), `cargo test -p erilaz --test budgets` | proven, round 6. That every invisible character is rejected in every place is proven by `cargo test -p erilaz-lexer` |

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

### Round 6, 2026-12-22: checker, interpreter, library, command, REPL, examples, docs

* Read `GOAL.md` and `SPEC.md` in full. Built stages 4 to 9: `erilaz-checker`,
  `erilaz-runtime`, `erilaz-capability` and `erilaz`, twelve examples, `README.md` with a
  demo, and `scripts/verify.sh`.
* **Defects found by the tests of this round, each fixed at its cause.**
  * A type that repeats its parts doubled with every binding, and sixty bindings used up
    the memory of the machine: the size of a type was checked at the end of the statement,
    after the type had been written out, and the binding kept the type that was refused.
    It is now measured before the name is bound, without writing it out, and a refused
    type is not kept. New limit `max_type_parts`.
  * The evaluator at `max_eval_depth` needed 20 MiB of stack in a debug build. The host
    falls back to a quarter of 64 MiB when the system refuses more, so there the process
    would have been aborted. It needs 6 MiB now, and the test runs on that quarter.
* **Where the plan of `DECISIONS.md` was changed**, with the reasons in its rows: the
  checker writes a second tree and no side table; JSON has no crate of its own.
* **Choices the spec left open**, recorded in both files: a field is named in JSON by its
  ASCII form; `\to_json` is limited to what can be decoded again; a function cannot be
  named above a binding it uses; a link that leads to nothing is refused.
* My own test slips, corrected without weakening a check: columns counted wrong by hand in
  three expected outputs, and an audit that took `SourceFile::` for file access.
* The tests of `erilaz-core` expect 17 limits now and not 16, for the new one.

Output of `scripts/verify.sh --clean` on `86ca6bb`, the commit before the one that records
it here:

```text
clean checkout of 86ca6bb
ok      1  formatting
ok      1  lints
ok      1  every test (229 tests)
ok      2  examples run as expected
ok      2  examples, in both spellings (3 tests)
ok      3  one tree for both spellings (1 tests)
ok      4  the formatter, by the command (1 tests)
ok      4  the formatter, on its own (40 tests)
ok      5  ill-typed programs never run (1 tests)
ok      6  no input takes it down (7 tests)
ok      7  grants (9 tests)
ok      8  nothing unsafe or undone (5 tests)
ok      9  the spec matches the code (5 tests)
ok      9  every diagnostic code (31 tests)
ok      10 PROGRESS.md names its evidence (1 tests)
ok      11 digests and encodings (21 tests)
ok         README.md is true (5 tests)
ok      11 budgets (5 tests)

every check passed
```

Round 6, by Claude.
