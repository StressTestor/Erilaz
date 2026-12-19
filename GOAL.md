# Erilaz v0: build brief

Erilaz (ᛖᚱᛁᛚᚨᛉ) is a statically typed programming language written in Norse runes. This file is the full brief. Read all of it before writing code, and re-read it at the start of every round.

## 1. Mission

Build Erilaz v0 end to end in this repository: a hand-written lexer and parser, a static type checker, a tree-walking interpreter, a formatter, a script runner and a REPL, all in stable Rust, with a spec, tests and runnable examples. Source files use the `.erz` extension. The binary and the main crate are named `erilaz`.

Pipeline order is fixed: lex, parse, type-check, then interpret. A program that fails the type checker never runs.

## 2. Fixed decisions (settled by the owner, do not change)

1. A real language, not a skin over another one. Own parser, no parser generators. No bytecode or VM in v0.
2. Identifiers and keywords use the 24 Elder Futhark runes in section 4.
3. Every keyword is exactly one Elder rune and has exactly one ASCII alias, which is that rune's name from the table in section 4. The owner's working examples are `gebo` / ᚷ for return and `raido` / ᚱ for loop. The token table is not final: propose a complete one in SPEC.md, keep it in a single data table in the code, and never hardcode keyword glyphs anywhere else in the implementation.
4. Source can be typed on a normal keyboard. ASCII input and rune input are both accepted and may be mixed in one file. There is no blanket phonetic transliteration: bare Latin text is never silently turned into runes.
5. Integer literals: decimal, `0x` hex, and Younger Futhark hex with its own prefix. The Younger 0 to F mapping in section 4 is a design convention of this language. Do not describe it as historical and do not reuse it as an instruction encoding.
6. Static types with local inference. Every function declares its parameter types and return type.
7. Option-like and Result-like values for absence and recoverable failure. No null, no exceptions as control flow.
8. Free-form JSON is an explicit `Json` value type. There is no unchecked `any`. Data crossing a boundary is validated and decoded into typed values, and decoding returns a Result.
9. Scripts and a REPL both exist and share one pipeline.
10. Memory-safe runtime, safe I/O defaults, least privilege. Types do not make hostile input safe, and a Rust host is not a sandbox. The docs must say so plainly.

## 3. Default decisions (not yet confirmed by the owner)

Implement these exactly as written. Copy the list into DECISIONS.md under "Owner review" so each one is easy to revisit. Keep each one isolated in the code so it can be changed later without a rewrite.

1. **Alias spelling.** The ASCII alias of a rune is the first name in its Unicode character name, lowercased, as listed in section 4. All 24 aliases are reserved words in ASCII form, including those not yet bound to a keyword.
2. **Closed identifier alphabet.** An identifier is one or more Elder runes, and may contain ASCII digits and `_` after the first rune. Bare Latin identifiers are not legal. Type names and standard library names are ordinary rune identifiers, so the grammar must tell types from values by position, since runes have no case.
3. **Rune escape.** On an ASCII keyboard an identifier is written as `\` followed by escape keys from section 4, plus digits and `_`. Example: `\fib` is ᚠᛁᛒ. The keymap is one-to-one in both directions. `c` and `v` are not in it and are a lex error inside an escape. No digraphs.
4. **Keyword boundary.** Longest match. A keyword glyph is a keyword only when it is a complete one-rune token. `ᚷ ᚠᛁᛒ` is "return fib" and `ᚷᚠᛁᛒ` is a single four-rune identifier. A single-rune identifier that equals a keyword glyph is unavailable. When an unbound identifier starts with a keyword glyph, the diagnostic suggests the missing space.
5. **Younger hex prefix.** `0y` followed by one or more Younger runes from section 4, for example `0yᚢᚠ` for 0x10.
6. **Canonical saved form.** Runes. `erilaz fmt` rewrites keyword aliases and `\` escapes to runes. `erilaz fmt --ascii` produces the all-ASCII form. The formatter never changes which identifier a name refers to, never alters the bytes inside a string or comment, and never changes the radix of a literal.
7. **Type surface.** Built in: Int (64-bit signed), Float (64-bit), Bool, Str (UTF-8), Unit, List, Map, Option, Result, Json, and three types that carry a security rule (amendment 4 in section 10): Bytes (a byte string, with digests and encodings in the standard library), Path (the only thing a file function takes: a text becomes a path by a checked conversion, or by being a literal of the script) and Sealed (a secret: it cannot be printed, compared with `==` or encoded, and its content leaves it only by an explicit unsealing). User-defined structs and enums with payloads, plus exhaustive `match`, are in. User-defined generics are out: the built-in constructors are the only parametric types.
8. **Arithmetic.** Integer overflow and division by zero are runtime errors with a diagnostic and a nonzero exit. Nothing wraps silently.
9. **Mutation and aliasing.** Value semantics. Bindings are immutable unless declared mutable. No shared mutable references. Closures capture by value. If reference cycles are still possible, document how they are handled.
10. **Threat model.** v0 defends a trusted script that processes hostile input. Running a hostile script is out of scope, and README.md says so.
11. **Privilege.** Deny by default. A script can write to stdout and stderr and read stdin, and nothing else, unless launched with grants such as `--allow-read=<path>`, `--allow-write=<path>` or `--allow-env=<NAME>`. The REPL gets the same default. No network, no process spawning and no FFI in v0. A run can be bounded at launch with `--max-steps=<n>` and `--max-memory=<bytes>`, and `erilaz check --grants <file.erz>` lists the grants a script could use without running it (amendment 6 in section 10).
12. **Punctuation.** ASCII operators and delimiters. The three runic punctuation marks (U+16EB to U+16ED) are reserved and unused.

## 4. Alphabet tables (normative)

Elder Futhark: identifiers and keywords. Any other codepoint from the Runic block inside an identifier is a lex error that names the codepoint.

| Rune | Codepoint | ASCII alias (reserved word) | Escape key |
|---|---|---|---|
| ᚠ | U+16A0 | `fehu` | `f` |
| ᚢ | U+16A2 | `uruz` | `u` |
| ᚦ | U+16A6 | `thurisaz` | `x` |
| ᚨ | U+16A8 | `ansuz` | `a` |
| ᚱ | U+16B1 | `raido` | `r` |
| ᚲ | U+16B2 | `kauna` | `k` |
| ᚷ | U+16B7 | `gebo` | `g` |
| ᚹ | U+16B9 | `wunjo` | `w` |
| ᚺ | U+16BA | `haglaz` | `h` |
| ᚾ | U+16BE | `naudiz` | `n` |
| ᛁ | U+16C1 | `isaz` | `i` |
| ᛃ | U+16C3 | `jeran` | `j` |
| ᛇ | U+16C7 | `iwaz` | `y` |
| ᛈ | U+16C8 | `pertho` | `p` |
| ᛉ | U+16C9 | `algiz` | `z` |
| ᛊ | U+16CA | `sowilo` | `s` |
| ᛏ | U+16CF | `tiwaz` | `t` |
| ᛒ | U+16D2 | `berkanan` | `b` |
| ᛖ | U+16D6 | `ehwaz` | `e` |
| ᛗ | U+16D7 | `mannaz` | `m` |
| ᛚ | U+16DA | `laukaz` | `l` |
| ᛜ | U+16DC | `ingwaz` | `q` |
| ᛞ | U+16DE | `dagaz` | `d` |
| ᛟ | U+16DF | `othalan` | `o` |

Younger Futhark, long-branch forms: digits for `0y` literals only. Nine of these share a codepoint with an Elder rune, which is why the prefix is mandatory.

| Value | Rune | Codepoint |
|---|---|---|
| 0 | ᚠ | U+16A0 |
| 1 | ᚢ | U+16A2 |
| 2 | ᚦ | U+16A6 |
| 3 | ᚬ | U+16AC |
| 4 | ᚱ | U+16B1 |
| 5 | ᚴ | U+16B4 |
| 6 | ᚼ | U+16BC |
| 7 | ᚾ | U+16BE |
| 8 | ᛁ | U+16C1 |
| 9 | ᛅ | U+16C5 |
| A | ᛋ | U+16CB |
| B | ᛏ | U+16CF |
| C | ᛒ | U+16D2 |
| D | ᛘ | U+16D8 |
| E | ᛚ | U+16DA |
| F | ᛦ | U+16E6 |

## 5. Security and robustness requirements

1. `#![forbid(unsafe_code)]` in every crate.
2. No input may crash the host. The lexer, parser, checker and interpreter return errors for arbitrary bytes, invalid UTF-8 and pathological programs. No panics reachable from user input.
3. Enforce explicit depth limits on parser nesting, type recursion and the interpreter call stack, so that deep input produces an Erilaz error. A Rust stack overflow aborts the process, so relying on the host stack is not acceptable.
4. The JSON parser has depth and size limits and rejects what it cannot represent exactly.
5. All filesystem and environment access goes through one module that checks grants. Paths are canonicalized before the check. `..` traversal and symlinks that leave a granted directory are denied. Document the remaining time-of-check race as a known limitation.
6. Nothing in a source file may be invisible to its reader. Reject Unicode bidirectional control characters in source; reject every other character that cannot be seen (the default-ignorable code points of Unicode, the line and paragraph separators) and every control character other than tab and the line endings, in strings and comments too, so that such a character can be written only as a visible escape in a string (amendment 3 in section 10). Escape control characters when echoing source or input in diagnostics.
7. Keep dependencies minimal. Justify each one in DECISIONS.md. No dependency may run network access at build time.
8. Text written by a program does not drive the terminal it is shown on: the printing functions write control characters as visible escapes, and writing them raw is a separate, explicit function (amendment 5 in section 10).
9. The digests of the standard library are written in this repository and tested against the published vectors of their standards. Nothing asymmetric and no cipher is written here: v0 has none (amendment 4 in section 10).

## 6. Deliverables

1. A Cargo workspace on pinned stable Rust, with lexer, parser, formatter, checker and interpreter as separately testable units.
2. The `erilaz` CLI: `run <file.erz>`, `check [--grants] <file.erz>`, `fmt [--check] [--ascii] <paths>`, `repl`.
3. A REPL with multi-line input, persistent bindings, a way to show the type of an expression, and rune echo of ASCII input.
4. SPEC.md: the full token table, the grammar in EBNF, typing rules, evaluation semantics, the standard library, and every limit with its default.
5. DECISIONS.md: every choice you made that this brief does not dictate, with a one-line reason, plus "Owner review" and "Blocked" sections.
6. README.md: quickstart, how to type the language on a normal keyboard, the threat model, and what v0 does not do.
7. PROGRESS.md: updated at the end of every round with what is done, what is next, and the evidence for each item in section 9.
8. `examples/`: at least eight programs, each in rune form with an ASCII twin and an expected-output file. Cover recursion, loops, structs, enums and match, Option and Result handling, JSON decoding with validation of bad input, a granted file read, and a denied file read.
9. `scripts/verify.sh`: one command that runs everything in section 9 and exits nonzero on any failure.

## 7. Process rules

1. Write SPEC.md and DECISIONS.md first and commit them before any implementation.
2. Build in this order: lexer, parser, formatter, type checker, interpreter, standard library and I/O, REPL, examples, docs. Commit after each stage with its tests passing.
3. Never weaken, delete, skip or `#[ignore]` a test to make it pass. No `todo!()`, `unimplemented!()` or stubbed features in the final tree.
4. Sections 2 and 3 are not reopened without a reason. A decision in them may be changed when it makes sense to do so (amendment 2 in section 10): the change is recorded in section 10 with its reason before any code follows it, and the section it changes is edited to match. If a decision cannot be implemented as written and no change makes sense, record why under "Blocked" in DECISIONS.md and stop.
5. Work only inside this repository. Its home is `https://github.com/StressTestor/Erilaz`: push every commit there (amendment 1 in section 10). Do not publish to crates.io, and do not contact any service other than the crate registry and that remote.
6. Do not claim completion from memory. Run the verify script and record its output.

## 8. Out of scope for v0

Bytecode or a VM, user-defined generics, a module or package system beyond what single-file scripts need, an LSP, concurrency, networking, FFI, performance work, and publishing.

## 9. Definition of done

All of the following hold on a clean checkout, and `scripts/verify.sh` proves each one:

1. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --workspace` all pass.
2. Every example runs and matches its expected output, including the expected failure of the denied file read.
3. For every example, the rune form and the ASCII twin parse to the same AST.
4. Formatter properties hold under generated input: formatting is idempotent, `fmt --ascii` followed by `fmt` returns the original canonical file, and string and comment bytes are unchanged.
5. The type checker rejects a suite of ill-typed programs with the expected diagnostics, and none of them executes.
6. Robustness tests pass: random bytes, invalid UTF-8, and nesting far past the limits all produce errors and never a panic or abort.
7. Privilege tests pass: no access without a grant, and traversal and symlink escapes are denied.
8. No `unsafe`, `todo!` or `unimplemented!` anywhere in the tree, and every crate forbids unsafe code.
9. SPEC.md matches the implementation: the keyword table in the spec is generated from, or tested against, the table in the code.
10. PROGRESS.md lists each item above with the command that proves it.
11. The security rules added by amendment hold, each by a test: every invisible or control character is rejected in every place of a source file it could stand in; printed text carries no raw control character; a sealed value appears in no output, display or JSON text; a text that is not a literal is refused where a path is expected; the digests match the published vectors; a run stops at its step and memory budgets with a diagnostic.

## 10. Amendments

The owner wrote this brief and may change it. On 2026-12-19 the owner said of its rules, in these words: "those rules can change if it makes sense to do so. obviously you can push to the repo". Each change made since is listed here with the section it changes, what that section said before, and the reason. The sections above are edited to match, so the brief reads as it holds now and this list is the record of what it said.

A change to this brief is made only where it makes sense for the language, never to make a test pass or a stage easier. Section 7.3 is not open to amendment by the builder: no test is weakened, deleted, skipped or ignored under this section.

| # | Date | Section | Before | Now | Reason |
|---|---|---|---|---|---|
| 1 | 2026-12-19 | 7.5 | "Local commits only. Do not push, create remotes, publish to crates.io, or contact any service other than the crate registry." | Every commit is pushed to `https://github.com/StressTestor/Erilaz`. | The owner made that repository the home of the source on 2026-12-19 and confirmed it: "obviously you can push to the repo". A stage that exists in one working tree only can be lost with it. |
| 2 | 2026-12-19 | 7.4 | "Do not relitigate sections 2 and 3. If one of them cannot be implemented as written, record why under 'Blocked' in DECISIONS.md and stop." | Sections 2 and 3 may be changed when it makes sense, each change recorded here first. | The owner: "those rules can change if it makes sense to do so". The record keeps a change from being made silently, and keeps what the owner wrote apart from what the builder changed. |
| 3 | 2026-12-19 | 5.6 | "Reject Unicode bidirectional control characters in source, and escape control characters when echoing source or input in diagnostics." | Every character that cannot be seen is rejected in source, in strings and comments too: bidirectional controls, the other default-ignorable code points, the line and paragraph separators, and control characters other than tab and the line endings. | The lexer of round 2 rejected the bidirectional controls and accepted a zero-width space in a string, a 28-character payload of Unicode tag characters in a comment and terminal escape sequences in a raw string, and the formatter kept each byte. A literal that displays as one text and holds another deceives the reader as a bidirectional control does; tag characters and variation selectors are read by language models and seen by nobody, in a repository that agents read every round. Cost, accepted: an emoji with a variation selector or a joiner, and the zero-width non-joiner of Persian, must be written as `\u{…}` escapes in a string and cannot stand in a comment or a raw string. |
| 4 | 2026-12-19 | 3.7, 5 | The built-in types were Int, Float, Bool, Str, Unit, List, Map, Option, Result and Json. Files were named by `Str` and read as `List<Int>`. There were no bit operations and no digests. | `Bytes`, `Path` and `Sealed` are built-in types. Bit operations on `Int` are functions. The standard library has hex and base64, SHA-256 and keyed SHA-256 (HMAC), and a comparison in constant time, all written in this repository. | The owner wants the language security-centric, and asked what security tooling it could carry. A type of the surface has to be settled before the checker is built: the standard library, the examples and the ill-typed suite are written on it. `Bytes`: a file of bytes as a list of 64-bit integers cannot be hashed, encoded or held in memory at size. `Path`: the one place v0 can be made to misuse hostile input is a path built from it, so a text reaches a file function only as a literal of the script or through a conversion that can refuse it. `Sealed`: a secret read from the environment is a `Str` like any other, one `\println` away from a log. Digests in the tree, against published vectors, because a dependency is refused by 5.7 and a hash has no secret-dependent branch to get wrong; ciphers and signatures are left out because that argument does not hold for them. |
| 5 | 2026-12-19 | 5 (new item 8) | Printing wrote the bytes of a string to the terminal as they were. | `\print`, `\println`, `\eprint` and `\eprintln` write control characters as visible escapes; `\print_raw` and `\eprint_raw` write a text as it is; `\show` gives a text with nothing hidden in it. | The threat model is a trusted script over hostile input. A script that prints a line of its input hands the terminal to whoever wrote the line: escape sequences that rewrite the screen, a carriage return that overwrites what was printed. The safe form is the default, and the raw form has to be asked for by name. |
| 6 | 2026-12-19 | 3.11, 6.2 | A run was bounded only by the limits on a single value and on nesting. Nothing listed what a script could touch short of running it. | `--max-steps=<n>` and `--max-memory=<bytes>` bound a run at launch; `erilaz check --grants` lists the grants a script could use. | A loop driven by hostile input ends only when the input lets it. The step budget is exact; the memory budget counts the bytes held by live strings, byte strings, lists and maps, which is what the interpreter can count without unsafe code, and not the memory of the process. The list of grants is what a reader checks before granting anything. |

Considered and left out of v0, so that the question is not asked again without a new reason: capabilities as values (no gain without modules: every line of a single-file script is the script's own); a general taint type on input (the only sink v0 has is a path, which `Path` covers; a type on every string of input would be carried through every string function for nothing); a sandbox of the operating system and directory-relative opening (both need unsafe code or a dependency on the pinned toolchain, which 5.1 and 5.7 refuse); a hostile script in the threat model (it would have to hold against the script author in every stage, and section 3.10 stays as it is).
