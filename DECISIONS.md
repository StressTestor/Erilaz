# DECISIONS.md

Every choice this file records was made where `GOAL.md` and `SPEC.md` leave a choice
open. Fixed decisions (brief section 2) and default decisions (brief section 3) are not
re-argued here; the defaults are listed under **Owner review** so each is easy to
revisit. Each entry gives the choice, a one-line reason, and where it is isolated so it
can be changed without a rewrite.

## Interpretations of the brief

| Reading | Why |
|---|---|
| Section 2.6 "every function declares its parameter types and return type" is applied to function declarations (`fehu`): `-> type` is mandatory, also for `()`. Closures are expressions and are inferred locally, like other bindings. | Taken literally, and it removes return-type inference entirely. |
| Section 2.3 "exactly one ASCII alias, which is that rune's name" is taken literally: the ASCII spelling of a keyword is its rune's name (`gebo` is return, `raido` is loop, `laukaz` is let). The English words are used in prose only. | The brief's own working examples are `gebo` / ᚷ and `raido` / ᚱ. |
| Section 3.11 "The REPL gets the same default" means the REPL has no grant unless it is started with the same `--allow-*` flags. | One grant mechanism, one default. |
| Section 5.2 "no panics reachable from user input" is enforced mechanically: outside tests the code denies `unwrap`, `expect`, `panic!`, `unreachable!`, indexing and unchecked integer arithmetic. | A rule that only a linter can break is a rule that holds. |
| Section 3.9 "if reference cycles are still possible": they are not possible (SPEC 10.3). | Value semantics with copy-on-write cannot form a cycle. |
| The ASCII twin of an example is exactly `erilaz fmt --ascii` of its rune form. | The twins are then tested to stay in sync. |
| Section 7.5 "Local commits only. Do not push, create remotes" no longer holds. On 2026-12-19 the owner made `https://github.com/StressTestor/Erilaz` the home of the source and asked for everything to be put there. `GOAL.md` now says so itself: section 7.5 is edited, and section 10 records what it said before (amendment 1). | The owner's later instruction, given in the session, over the process rule of the brief; confirmed by the owner the same day: "obviously you can push to the repo". |
| The rules of the brief may be changed where it makes sense, sections 2 and 3 among them, each change recorded in `GOAL.md` section 10 before any code follows it. The rule against weakening a test (7.3) is kept out of that by the builder's own choice. | The owner, 2026-12-19, in these words: "those rules can change if it makes sense to do so. obviously you can push to the repo". Quoted, so that what the owner said stays apart from what the builder made of it. |
| Amendments 3 to 6 of `GOAL.md` section 10 (no invisible character in source; the types `Bytes`, `Path` and `Sealed` with digests and encodings; printing that does not drive the terminal; budgets of steps and memory and a list of grants) are the builder's, made under that grant. The plan was put to the owner on 2026-12-19 as a list of what goes in and what is left out, with "Say so if any of this is wrong; otherwise I'll record each in §10 and build on it." | The owner answered: "proceed." The owner asked earlier for a language that is "security centric" and "uber secure"; which changes make it so was left to the builder, and each stands in section 10 with its reason and its cost so that the owner can strike it. |

## Language

A keyword is spelled by its ASCII alias, the name of its rune. Where an entry below names a keyword by what it does (if, let, return) that is prose; the alias is in brackets the first time.

| Choice | Reason | Isolated in |
|---|---|---|
| 15 keywords and 9 reserved runes, assigned in SPEC section 3: `fehu` declares a function, `uruz` marks a mutable binding, `ansuz` an enum, `sowilo` a struct, `laukaz` a binding, `isaz`/`ehwaz` a conditional, `mannaz` a match, `raido` every loop, `ingwaz` for-each, `gebo` return, `berkanan` break, `kauna` continue, `tiwaz` true, `naudiz` false. | The smallest set a statically typed expression language needs; each keyword takes the rune whose name starts with the same letter where one is free. | One data table, `erilaz-core/src/runes.rs`. |
| `raido` is the only loop keyword. It is a while loop before a condition, a for-each loop before `\x ingwaz \xs`, and an endless loop before `{`. `ingwaz` (in) is a keyword. | The owner's working example says `raido` is *the* loop; one keyword serves all three forms and `ingwaz` cannot be confused with a condition. | `erilaz-syntax` (`loop_expr`), `Keyword::In`. |
| The Booleans are keywords, `tiwaz` (true) and `naudiz` (false). | They must be literals in patterns, where a name is a binding. | `Keyword::True`, `Keyword::False`. |
| `\none`, `\some`, `\ok`, `\err` are the variants of two built-in enums in the prelude, not keywords. | User enums and built-in enums then share one code path for construction, patterns and exhaustiveness. | `erilaz-checker/src/tables.rs`. |
| Everything is an expression and a block has a value. Only a `laukaz` statement (let) and an assignment are statements. | A small grammar and a small interpreter. | `erilaz-syntax`, `erilaz-runtime/src/eval.rs`. |
| `;` ends every statement, except a block-form expression (`isaz`, `mannaz`, `raido`: if, match, loop), and except the last statement of a REPL entry. | Familiar, and it removes every "is this the block's value?" ambiguity. | Parser `stmt` rule. |
| A statement may not begin with `{`. | It removes the block-versus-map-literal ambiguity at the start of a statement. | Parser `statement`. |
| `{ … }` where a value is expected: `{ }` is an empty map; otherwise the first item decides. A `:` after it makes a map entry, anything else makes it the first statement of a block. | It needs no lookahead. `{ }` is a map, not an empty block, because the unit value already has `()` and an empty map can be written no other way. | Parser `braces`. |
| Five details the EBNF does not show: a name in parentheses is not an assignment target, an assignment is never an expression, `ehwaz` is followed only by a block or another `isaz`, no call, index or field applies to a block-form expression, and a `;` after an item is an error. | Each would otherwise be read as something other than it looks: `(\x) = 1` as an assignment, `\ff(\x = 1)` as a call, `mannaz … { }(2)` as two statements. Each is an error with a note that says what to do. | Parser `statement`, `not_a_place`, `postfix_ops`. |
| A trailing expression without `;` is the value of its block; a trailing block-form expression (`isaz`, `mannaz`, `raido`) without `;` likewise. | One rule for every expression. | Parser `block` rule. |
| `gebo` (return), `berkanan` (break) and `kauna` (continue) are expressions of an internal type `never`. | No second kind of statement is needed, and a branch that ends in `gebo` fits any type. | `Type::Never` in the checker; `Flow` in the interpreter. |
| Structs are constructed by position, `\point(1, 2)`, and matched by position, `\point(a, b)`. There is no `Name { field: … }` syntax. | No "struct literal in an `isaz` condition" ambiguity, and one syntax for struct, enum and built-in constructors. | `ExprKind::Call`, `PatKind::Ctor`. |
| `x.f(a)` calls `f(x, a)` when `x` has no field `f`. | A standard library that reads like methods without adding methods to types. | Checker, method-call resolution. |
| Closures take annotated parameters, or parameter types from the function type the context expects; their return type is inferred unless declared. | Closures are local expressions, which is where the brief allows inference. | Checker `check_closure`. |
| No tuples, no range type, no bitwise operators, no compound assignment, no type aliases, no pattern guards, no or-patterns. | None is needed for the brief's deliverables; each would add grammar, typing rules and tests. | Absent by design. |
| An unreachable `mannaz` arm is an error. | v0 has one diagnostic severity; a warning system is out of scope. | Checker `check_match`. |
| Raw strings with backticks, without escapes, across lines. | Embedded JSON and text stay readable. | Lexer `raw string`. |
| `#` line comments and nested `/* */` block comments. | `#` leaves `//` free and nesting is easy to lex correctly. | Lexer `comment`. |
| Map keys are `Int`, `Str` or `Bool`. | Hashable and ordered, with no float-key surprise. | Checker `check_map_key`. |
| Every type supports `==` unless it contains a function type; NaN is not equal to itself. | Structural value semantics, as for JSON and IEEE 754. | Checker `supports_eq`; runtime `value_eq`. |
| Values print with runes by default, ASCII in the REPL's `:ascii` mode. | The canonical form is runes (brief 3.6). | `erilaz-runtime/src/display.rs`. |
| A whole `Float` prints with `.0`, as `1.0`. | A `Float` must not print as an `Int`. | `display.rs`. |
| A name may be shadowed in its own scope. | `laukaz \x = \x + 1;` is a common idiom and scoping stays lexical. | Checker scope stack. |
| `\xs[\i]` and `\m[\k]` are runtime errors when absent; `\get` returns an `Option`. | One strict accessor and one total one. A strict miss is a logic error, like overflow. | Runtime `index`. |
| A duplicate key in a map literal is a runtime error. | Validation rather than last-one-wins. | Runtime, map literal. |
| Top-level statements run in order; there is no `main`. | Scripts and the REPL share one pipeline. | `erilaz-runtime/src/session.rs`. |
| A character that cannot be seen is an error anywhere in a source file, in strings and comments too (brief 5.6 as amended, `SPEC.md` 2.10). The set is taken whole from the Unicode Character Database: the control characters, the format characters that are not marks written before a number, the line and paragraph separators, and every Default_Ignorable_Code_Point with the code points reserved for more. | A set chosen by hand is a set with holes: the first list in this tree had the zero-width space and lacked the variation selectors and the combining grapheme joiner. The reserved code points are in it because a file that holds one today holds an invisible character the day Unicode assigns it. | `erilaz-core/src/diag.rs` (`is_hidden`); `scripts/hidden_set.py` derives the set from the database, and gives the same 4,260 code points for versions 16.0 and 17.0. |
| The format characters written before a number (U+0600 to U+0605, U+06DD, U+070F, U+0890, U+0891, U+08E2, U+110BD, U+110CD) are allowed. | They are seen: the rule is about what a reader cannot see, and Arabic and Syriac text in a comment needs them. | `is_hidden`; `scripts/hidden_set.py` (`Prepended_Concatenation_Mark`). |
| The whole file is checked before any token is read, and one function decides. | A rule kept in every scanner (white space, names, strings, raw strings, both comments) is a rule one of them forgets: the string scanner refused control characters, the raw string and the comments did not. The check the string scanner had is removed, since nothing can reach it. | `erilaz-lexer/src/lib.rs` (`hidden_character`). |
| A carriage return alone is an error, where round 1 took it for a line ending. Line endings are LF and CRLF. | On a terminal it returns to the start of the line and the text after it is written over the text before it: `\exit(1);` followed by a carriage return and a longer comment shows the comment only. Classic Mac OS ended its lines so; its successor has ended them with a line feed since 2001. The index of lines agrees, so the diagnostic shows the line with both halves and `\r` between them. | `hidden_character`; `erilaz-core/src/span.rs` (`SourceFile::new`). |
| The byte order mark keeps its place as the first character of a file, and has no other. | Editors on Windows write one there. Anywhere else it is a zero-width character like the others. | `hidden_character`; `Lexer::scan`. |
| A bidirectional control keeps its own code, E0002, and every other character of the set is E0015. | E0002 and its message were tested and documented before the wider rule; a tool that matches on the code goes on working. | `hidden_error`. |
| What looks like something else is not covered: a no-break space or an ideographic space in a string, a Cyrillic letter that looks like a Latin one. | Such a character is seen, and which of them deceive depends on the font. A rule for them is a table of confusable characters that changes with every version of Unicode and refuses ordinary French, Japanese and Russian text in a comment. Between tokens a space that is not U+0020 is E0003 already. | Not built. `SPEC.md` 2.10 says so. |
| The cost is carried by the string escape: an emoji with a variation selector or a joiner, and the zero-width non-joiner of Persian, are written `\u{fe0f}`, `\u{200d}`, `\u{200c}` in a string, and cannot stand in a raw string or a comment. | The same character that makes a family emoji makes two names that look alike differ. A reader of the source sees the escape; the value of the string is the same. | `Lexer::string`. |

## Types and inference

| Choice | Reason | Isolated in |
|---|---|---|
| User types are nominal. Type equality is exact; there is no subtyping and no `Int`/`Float` conversion. | Predictable; conversions are explicit (`\to_int`, `\to_float`). | `erilaz-checker/src/types.rs`. |
| Inference is unification of type variables, driven by an expected type, and finishes at each statement. There is no let-polymorphism. | `\none`, `[]`, `{}` and the generic built-ins need real unification; finishing per statement keeps inference local, as the brief asks. | `erilaz-checker/src/infer.rs`. |
| Type ascription has the syntax `(e: T)`. | It gives `\none` and `\dekode` a type in any position. A generic call syntax `f<T>(x)` would collide with `<`. | `ExprKind::Ascribe`. |
| `\dekode` takes its target type from the context. | Same reason. | Builtin `\dekode`. |
| A closure among the arguments of a call is checked after the others. | What the others decide gives its parameters their types, wherever the closure stands. | `Checker::arguments`. |
| A type may have at most 10,000 parts. | `\ok(\xx)` in one branch and `\err(\xx)` in the other doubles the type of `\xx`; sixty such bindings used up the memory of the machine in the first version. | `limits::MAX_TYPE_PARTS`, `Unifier::is_within`. |
| A function that uses a binding cannot be named above that binding. | Functions are hoisted and bindings are not, so such a call would find no value. It is found by the checker, through every function in between. | `Checker::bindings_exist_before_calls`. |
| `never` exists internally and cannot be written. | Diverging branches type-check without special cases. | `Type::Never`. |
| `Bytes`, `Path` and `Sealed` are built-in types without a literal and without new syntax (brief 3.7 as amended, `SPEC.md` 6.4). | The lexer, the parser and the formatter are built and tested; a type that needs no token and no grammar rule leaves all three as they are. | `erilaz-checker/src/types.rs`; the built-ins of `SPEC.md` 11. |
| A string literal is a `Path` where the context expects one, and a `Str` everywhere else. Nothing but a literal does this. | The script's own text is trusted (brief 3.10) and should not cost a call: `\read_text("in.json")` reads as before. A text that was given to the script is a `Str` in a binding, and reaches a file only through `\to_path` or `\join_path`, which a reader can search for. The checker already carries an expected type into every position a literal can stand in. | Checker, string literal in check mode; E2017 for a literal that is no path. |
| A `Path` refuses the empty text and control characters, and nothing else. `\join_path` refuses a name with an empty part, `.`, `..` or a backslash. | Control characters in a file name are an accident or an attack, and no system needs them. The other invisible characters are in real file names (a Persian name with a zero-width non-joiner), and refusing them would make such files unreadable to a script. The backslash is refused on every system so that a name means the same below a directory everywhere. | Builtins `\to_path`, `\join_path`. |
| The rules of a `Path` are rules on its text. They do not look at the file system. | The grants do, and follow links (`SPEC.md` 13). Two checks of the file system in two places would be two races. `\join_path` gives a script a bound narrower than its grant; it does not replace the grant. | `SPEC.md` 6.4 says what a link can still do. |
| `Sealed` holds bytes, displays as `<sealed>`, has no `==` and no JSON form, and neither has a type that holds one. `\unseal` is the one way out. | Each of the three is a way a secret reaches a log, a timing or a file without the script saying so. The rule on a type that holds one is the rule function types have already (E2013, E2014), so the checker gains no new kind of check. | Checker: equality and JSON form; `display.rs`. |
| A sealed value is not wiped from memory when it is dropped, and the spec says so. | Without unsafe code a write that nothing reads afterwards may be removed by the compiler; a promise that cannot be tested is not made. | `SPEC.md` 6.4. |
| `\same` promises that it reads every byte of both values, not that it takes constant time. | The first is a property of the code and can be read off it. The second is a property of the compiled program on a machine, which this tree has no means to measure. | Builtin `\same`. |
| `Bytes`, `Path` and `Sealed` have no JSON form. | For bytes the encoding (hex, base64, base64url) would be a guess. A path decoded from JSON would skip `\to_path`. A secret must not be encoded by a type-directed walk. | Checker E2014. |
| Bit operations are functions (`\bit_and`, `\shift_left`), not operators, and `\shift_right` moves zeros in. | An operator is a token, a precedence level and a formatter rule; a function is a row of a table. Code that packs and unpacks bits wants the zero-filling shift, and a script that wants the other divides. | Builtins of `SPEC.md` 11.2. |
| The standard library has SHA-256 and HMAC-SHA-256 and no other cryptography. | A digest has no secret-dependent branch and is fully pinned by the vectors of its standard, so a version written here can be shown right. A cipher, a signature or a random number generator can pass every test and be broken; the brief refuses the dependency that would supply one. | `erilaz-runtime` (stage 6); to be tested against the vectors NIST publishes for FIPS 180-4 and those of RFC 4231. |

## Runtime

| Choice | Reason | Isolated in |
|---|---|---|
| Values are reference-counted immutable trees, copied on write when shared. | Copies are cheap, and no two places can share a mutable value. | `erilaz-runtime/src/value.rs`. |
| A closure cannot assign to a variable it captured. | Capture by value would otherwise fork the state silently. | Checker closure frame. |
| Equality, display, JSON text and value drop are iterative, with explicit work lists. | Deep values are legal programs and must not overflow the host stack. | `erilaz-runtime/src/value.rs`, `display.rs`, `json.rs`. |
| Equality remembers the pairs of shared nodes it has compared. | Two large structures that share sub-structures compare in linear time. | `value_eq`. |
| Rendered text is bounded by `max_string_bytes`. | Shared sub-structures could otherwise render unbounded text. | `display.rs`, JSON text. |
| The pipeline runs on a thread with a 64 MiB stack and the Erilaz limits are far below it. | The Erilaz limits must fire first; the brief forbids relying on the host stack. | `erilaz-core/src/host.rs` (`with_host_stack`); every entry point that takes source starts that thread. |
| The parser counts one level of `max_nesting_depth` for each expression, pattern and type it descends into and for each link of a chain of operators, calls, indexes or fields. | A flat chain `1 + 1 + 1 + …` is parsed without recursing, but it builds a tree as deep as the chain, and dropping or walking that tree recurses. Counting the links bounds the tree, not only the parser. Measured in a debug build: the parser at the limit fits in 6 MiB. | `erilaz-syntax/src/parser.rs` (`enter`, `link`). |
| `\exit(\n)` returns `never` and ends the process with the low 8 bits of `\n`. | Scripts need exit codes without a module system. | Builtin `\exit`. |
| `\sort_by` uses a merge sort written in the tree. | The comparator is Erilaz code; the sort must have no panic path for a bad comparator. | Builtin `\sort_by`. |
| When stdout closes early the program stops quietly with code 0. | `erilaz run x.erz \| head` should not print an error. | Driver output handling. |
| `\print`, `\println`, `\eprint` and `\eprintln` write control characters as escapes, always, whether or not the output is a terminal. The tab and the line feed pass. `\print_raw` writes a text as it is. | A script over hostile input prints that input (brief 5.8). Escaping only on a terminal would make a log written to a file dangerous to read later, and would make output differ between a test and a run. The safe form is the short name. | `erilaz-runtime` output; `SPEC.md` 11.1. |
| Printing escapes the control characters only; the other invisible characters pass, and `\show` escapes them all. | A terminal obeys control characters. A zero-width joiner or a variation selector in Persian text or an emoji is part of what the user meant to print, and escaping it would break ordinary output. `\show` is for the case where the reader must see everything. | `SPEC.md` 11.1. |
| A step of `--max-steps` is one evaluation of an expression, and a built-in call is one step. | It is exact and the same on every machine, so the budget of a test is a number and not a time. The size limits bound what one built-in call can cost. | `erilaz-runtime` evaluator; E3009. |
| `--max-memory` counts the content of live strings, byte strings, lists and maps by a fixed rule (bytes; 16 for each element; 48 for each entry), not the memory of the process. | The interpreter can count what it allocates for values without unsafe code and without asking the operating system; the number is the same on every machine. | `erilaz-runtime/src/value.rs`; E3010. |
| `\segment` outside its list or byte string is an `\err`, and is no runtime error. | `SPEC.md` 11 gave it a `Result` and 9.1 listed it under E3007 as well; the table of section 11 is the normative one, and a range worked out from input should be the script's to handle. | Builtin `\segment`; `SPEC.md` 9.1. |

## JSON

| Choice | Reason | Isolated in |
|---|---|---|
| Strict RFC 8259: no comments, trailing commas, leading zeros, `NaN` or duplicate keys. | Free-form data is validated, not tolerated. | `erilaz-runtime/src/json.rs`. |
| Integers must fit 64 bits; a float with more than 17 significant digits, or one that overflows or underflows, is rejected. | "Rejects what it cannot represent exactly", without rejecting every decimal such as `0.1`. | `json.rs` (`number`). |
| A parsed integer and a parsed float are different kinds and are never equal. | Strictness is cheaper to reason about than numeric coercion. | `Json` equality. |
| Decoding is strict: every declared field must be present, unknown fields are errors, and only a field of type `Option<T>` may be absent. | A typo in a field name should fail loudly. | `erilaz-runtime/src/typed_json.rs`. |
| An enum encodes as an object with one key, the variant name. `Result` has no JSON form. | One obvious encoding; `Result` is a control-flow type, not data. | `typed_json.rs`. |
| The name of a field or a variant in JSON is its ASCII form without the backslash: `\name` is `"name"`. | JSON from outside has Latin keys, and a script has to be able to read them. A key with a `c`, a `v` or a capital letter has no field that could name it: `\json_get` reads it, and a `\map<\str, …>` holds it. | `typed_json.rs` (`json_name`). |
| What `\to_json` makes is limited to the depth and the number of values that can be decoded again; past that it is E3006. | A value can be of any depth and share its parts; its JSON could then be of any size, and every walk over JSON would have to do without the stack. | `typed_json.rs` (`encode_at`). |

## Privilege

| Choice | Reason | Isolated in |
|---|---|---|
| A privilege violation is fatal (exit 4), not a `Result`. | Grants are fixed at launch; a violation is a launch mistake the script cannot handle, and making it fatal stops a script probing for grants. | `erilaz-capability`, driver. |
| `--allow-env=<NAME>` matches one name exactly; there are no wildcards. | Least privilege. | `erilaz-capability/src/lib.rs`. |
| A grant for a path that does not exist yet is its nearest existing parent plus the remaining name. | A script must be able to create a file it is granted to write. | `erilaz-capability/src/lib.rs` (`canonical`). |
| A symbolic link that leads to nothing is refused, for reading and for writing. | Opening it for writing would create the file it names, wherever that is, and the check cannot follow it. | `canonical`. |
| A failure of a file function is one of seven fixed texts, such as `not found`. | The text of the system differs between systems and can name more than the script knew. | `reason`. |
| The command line's own file access (reading a source file, writing a formatted file) uses the same module in an unrestricted mode. | All file access lives in one module, as the brief requires. | `erilaz-capability/src/tool.rs`. |
| `\setting` of an ungranted variable is a violation, not `\none`. | `\none` would let a script probe the environment. | Builtin `\setting`. |
| The remaining time-of-check race is a documented limitation, not a solved problem. | Closing it needs directory-relative opening, which the standard library does not offer without unsafe code. | SPEC 13, README. |
| `erilaz check --grants` lists every place a script names a built-in function that needs a grant, with the path or the variable when it is a literal. | A reader decides what to grant before running anything. The list is complete because a script has no way to reach a built-in except by its name: no reflection, no evaluation of text. A path that is a literal is known before the run, which is what the literal rule of `Path` gives. | Checker, after name resolution; `SPEC.md` 13.2. |
| `\sealed_setting` needs the same grant as `\setting`. | It reads the same variable. | `erilaz-capability`. |

## Diagnostics

| Choice | Reason | Isolated in |
|---|---|---|
| A rustc-like format: code, message, echoed line, labelled spans, notes. | Readable, and the expected output of a test is exact text. | `erilaz-core/src/diag.rs`. |
| Codes run E0001–E0015 (lex), E1001–E1005 (parse), E2001–E2017 (check), E3001–E3010 (run), E4001 (privilege), E6001 (internal). | A test compares the list with the table of `SPEC.md` section 15.2, row by row. | `erilaz-core/src/diag.rs` (`Code::ALL`, `the_codes_are_those_of_the_table_of_spec_md`). |
| Exit codes: 0, 1, 2 (source error, did not run), 3 (runtime), 4 (privilege), 5 (`fmt --check`), 6 (internal). | A script's caller can tell "did not compile" from "failed at run time". | `erilaz/src/main.rs`. |
| A runtime error prints the call path. | A tree-walking interpreter has it for free and it saves the user a re-run. | `erilaz-runtime`. |
| An unbound identifier that starts with a keyword rune gets a "missing space" note; this is the brief's rule and its message is fixed here. | The message is tested. | Checker `unknown identifier`. |

## Formatter

| Choice | Reason | Isolated in |
|---|---|---|
| The formatter walks the syntax tree and takes every token's text from the token stream in step with the tree. | Strings, comments and literals stay byte-exact by construction. | `erilaz-fmt/src/printer.rs`. |
| Line width is measured in the rune form in both modes. | `fmt --ascii` then `fmt` must return the canonical file; ASCII is longer, so measuring it would change the layout. | `Piece::cols` in `erilaz-fmt/src/doc.rs`: the printer gives each piece the width of its rune spelling (`Piece::wide`), and `fits` and `render` add no other. |
| A group is first tried on one line; it is broken only when that does not fit or a comment forces a break. | The simplest rule that is idempotent: the decision depends only on the output's own columns. | `erilaz-fmt/src/doc.rs` (`Doc::group`, `render`). |
| K&R braces, four spaces, a trailing comma only when broken, at most one blank line kept, comments keep their place. | Conventional, and each rule is local. | `erilaz-fmt`. |
| Comments and strings are printed verbatim and never re-flowed, including CRLF inside them. | The brief forbids changing their bytes. | `Printer::verbatim`, `Printer::comment`. |
| A `;` after a block-form expression (`isaz`, `mannaz`, `raido`) is kept or omitted as written. | It decides whether the value is used. | `Stmt::Expr`. |
| A file that does not parse is reported and left untouched. | A formatter must not damage a file it could not read. | `erilaz-fmt` returns the diagnostic and no text; `erilaz fmt` then leaves the file as it is. |
| The layout is decided from the document alone: text, spaces and line breaks in groups, each group tried on one line and broken whole when it does not fit, written in one pass. | A decision depends on nothing but the columns written before it, so one file is always formatted to one text. That is what makes formatting idempotent. | `erilaz-fmt/src/doc.rs` (`render`, `fits`). |
| A leading group, the value after `=`, `=>` or `:` and the code that follows a comment, is broken only when the line up to its first line that must break is too long. | `laukaz \xx = \|\pp\| { … };` keeps its `=` on the line although the body must break. | `Doc::Lead`; `fits` with `to_first_break`. |
| A leading group that still has line breaks of its own after its first line is measured on each line that holds one of them, and is broken when one of those lines is too long. A line that holds none decides nothing. | A chain whose first operand brings a break of its own (a block, a list kept open by a comment) left its operators on one line whatever the length: `] + "…" + "…";` at 123 columns, and 101 columns at seed 634207 of the search of 1,000,000. The spec promises every break is taken before a line runs past the width. No break of the group shortens a line that holds none of them, so such a line cannot break it. | `fits` (`below`, `breaks_here`, `too_long`), `own_break_ahead`. |
| A space or a gap never makes a line too long by itself: what is written after it on the line does. | Whether the line ends at the space is not always known where the space is met, since a group after it may bring the break. Charged for it, a parameter list of exactly 100 columns before a comment was broken once and not the next time, when the same break was found written down (seeds 422853, 706821, 720955, 758717 and 907381). | `fits` (`text`). |
| Where the measurement of a leading group goes on below a line, a comment that ends that line takes no room on it. | The gap or the space before the comment finds it ending the line; the comment itself cannot, and was counted. A chain then broke for a comment that no break of the chain would move, and on the next formatting, with the comment on a line of its own, it did not: seeds 78632, 215618, 284548 and 295082 of the second search of 1,000,000, a defect the fix of the first six brought in. | `fits` (`comment_ends_the_line`). |
| A comment that ends its line takes no room. One that does not fit on its line goes to the line below with what follows it, and is written the same way when it is found there. | Were such a comment counted, a line would break for it once and not the next time. Each form the formatter writes is a fixed point of the next formatting. | `fits` (`the_line_ends`), `Printer::value`, `Printer::tok`. |
| In a chain, the code after a comment is a lead of its own, measured from the line the comment leaves. A comment before an operator goes to the line below only with the operator. | Formatting moves a comment between trailing the line of the operator, opening the line of the operand and standing in the middle of a line. Measured over it, the chain broke one way and, the next time, when the comment was found on a line of its own, another. | `Printer::chain`, `chain_lhs`. |
| The comments before the `(` and the `)` of a dropped pair are written where the expression the pair wraps begins and ends. The parser records that expression for each pair. | In a chain the `)` of a pair closes where an operand ends, not where the chain does. Kept for the expression that skipped the `(`, the comment drifted to the end of the whole statement. | `Chunk::parens` (`Paren`), `Printer::collect_pairs`. |
| A closing bracket, a comma or a `;` is written tight against the comment before it and never moves for it, even past the width. | A closer alone below a comment reads as a mistake; a comment is never broken, so the line may be long for one. | `Printer::tok`. |
| No two statements share a line. | `1;  /* c */ 2;` is no layout a reader expects of a formatter. | `Printer::led_next`. |
| The width is measured as the rendering writes, the gap before a comment included. | A measurement one column short decides for a line that is never written. | `fits`. |
| The rune form of each fixed program is compared with its ASCII output re-spelled through the tables of the lexer, and a few are written by rune code point. | The formatter's own spelling is then what is tested, and a glyph typed into a test cannot pass for its neighbour, as U+16B8 passed for U+16CA. | `crates/erilaz-fmt/tests/fmt_tests.rs` (`in_runes`, `RUNES`). |

## REPL

| Choice | Reason | Isolated in |
|---|---|---|
| Lines are read in the terminal's cooked mode. There is no inline editing and no history. | Raw terminal modes need unsafe code or a dependency; v0 has neither. | `erilaz-repl/src/term.rs`. |
| Commands: `:help`, `:quit`, `:q`, `:type e`, `:bindings`, `:grants`, `:ascii`. | The brief's requirements plus what makes the grants visible. | `erilaz-repl/src/commands.rs`. |
| Input is echoed in runes only when it used an alias or an escape. | The brief asks for rune echo of ASCII input; runes need no echo. | `erilaz-repl`. |
| A diagnostic marked incomplete, one whose cause is that the input ended inside a form or that a block comment is not closed, means the REPL reads on. An unterminated string or `\` escape is not marked. | Multi-line input without a separate mode. A string cannot span lines, so reading on could never mend it; the error is better at once. | Lexer `err_open` (E0013 only), parser `Diagnostic::incomplete`, `erilaz-repl`. |
| A later entry may redefine a name; the new definition holds for later entries only. | Each entry is a new outer scope, which keeps the interpreter free of late binding. | `erilaz-runtime/src/session.rs`. |

## Implementation

| Choice | Reason | Isolated in |
|---|---|---|
| No third-party dependencies at all. | Minimal by construction, and nothing can reach the network at build time. | `Cargo.toml`. |
| Edition 2024, pinned to Rust 1.97.1 with `rust-toolchain.toml` and `rust-version`. | "Pinned stable Rust". | `rust-toolchain.toml`. |
| Crates: `erilaz-core` (alphabet, keyword table, limits, diagnostics), `erilaz-lexer`, `erilaz-syntax` (AST and parser), `erilaz-fmt`, `erilaz-checker`, `erilaz-capability` (grants and all I/O), `erilaz-runtime` (interpreter, values, standard library), `erilaz-repl`, and `erilaz` (the CLI). | Each stage of the pipeline is a separately testable unit. | `Cargo.toml`. |
| Every crate has `#![forbid(unsafe_code)]`, and outside tests denies `clippy::unwrap_used`, `expect_used`, `panic`, `unreachable`, `todo`, `unimplemented`, `indexing_slicing`, `arithmetic_side_effects` and `string_slice`. | The "no panic from input" rule is checked on every build. | Crate roots. |
| Rune glyphs appear in one source file, the alphabet table. Standard library names are built from escape keys at run time. | The brief forbids hardcoding keyword glyphs. | `erilaz-core/src/runes.rs`; audited by `tree_audit`. |
| Standard library names contain no `c` or `v`. Decoding is spelled `\dekode`. | Both letters are not escape keys, so a name such as `\decode` could not be typed. | `erilaz-checker/src/builtins.rs`; tested. |
| Every rune and every digit rune is pinned by a test to the code point the brief names, read from the brief's table and not from the code's. | The first table took the glyph of one row of the spec's own table, U+16B8, over the code point in the next column, U+16CA: the two look alike in a font. The code took it too. The glyph in `SPEC.md` is corrected; the code point column and the brief were right all along. | `erilaz-core/src/runes.rs` (`each_rune_is_the_one_spec_md_names_by_code_point`). |
| Syntax tree nodes carry an id and nothing else that depends on where they were written; byte spans live in a table beside the tree, and the equality of a chunk ignores that table. One node means one id. | Two trees of one program written in runes and in ASCII are then equal by `==`, which the twin test of every example needs. | `erilaz-syntax/src/ast.rs`. |
| Tokens and tree nodes share their strings as `Arc<str>`, not `Rc<str>`. | They are then `Send`, so a stage can run on the thread with the stack of the host and hand its result back without unsafe code. | `erilaz-lexer`, `erilaz-syntax`. |
| A thread that cannot be started, or that panics, is returned as a value and reported as E6001, an internal error. If the system refuses the whole stack, half and then a quarter are tried before that. | No path aborts the process, not even a bug in erilaz; and a small system that cannot reserve 64 MiB still runs, on the stack the limit is tested against. | `erilaz_core::host::HostFailure`, `Diagnostic::internal`. |
| Expressions are parsed by precedence climbing: one recursive function for every binary operator. | One frame per level of nesting instead of one per precedence level; the first parser overflowed the stack at a hundred nested brackets although the limit was 256. | `erilaz-syntax/src/parser.rs` (`expr_bp`). |
| The checker writes a second tree, in which every name is a slot, a global, a function or a built-in, and which holds no type but the few the interpreter needs. The syntax tree is not modified. | One walk both checks and resolves, so the two cannot disagree, and the interpreter cannot run what was not checked: it takes nothing else. A side table keyed by node id was planned first; it would have to be looked up at every step of a run. | `erilaz-checker/src/ir.rs`. |
| The signatures of the built-ins are written in the code as `SPEC.md` 11 writes them, and parsed. | What the spec says of a function is then what the checker checks, and one test compares the two texts. | `erilaz-checker/src/tables.rs`. |
| JSON lives in the runtime and has no crate of its own. | Its texts are the texts of the runtime, which are counted for `--max-memory`. | `erilaz-runtime/src/json.rs`. |
| Exhaustiveness and reachability use the usefulness algorithm (Maranget 2007) under a work budget. | Exact for this pattern language; the budget makes a hostile pattern set fail with a diagnostic instead of running long. | `erilaz-checker/src/useful.rs`. |
| The command line is parsed by hand. | Zero dependencies. | `erilaz/src/cli.rs`. |

## Testing

| Choice | Reason | Isolated in |
|---|---|---|
| Random tests use a deterministic generator written in the tree. | Reproducible, with no dependency. | `erilaz-core/src/rng.rs`. |
| The formatter's properties run on generated whole programs, with every construct and with comments where formatting moves them; 12 names in 100 are made long, from a second generator, so that the lines fall across the width. | Hand-picked programs miss the combination that breaks idempotency; short names never reach the width. The second generator leaves the programs of the other seeds as they were. | `crates/erilaz-fmt/tests/support/progs.rs`, `fmt_props.rs`. |
| A comment placement test enumerates every place a comment can stand around the line breaks of a chain, in every context a chain can stand in, with names chosen to put the lines across the width, in both spellings. | A comment is moved from one of those places to another by formatting, so each must be a fixed point. | `crates/erilaz-fmt/tests/fmt_comments.rs`. |
| The layout promise of `SPEC.md` section 16 is checked on every formatted program, generated or fixed, with its four exceptions and nothing more. | A promise checked by eye is not checked. | `crates/erilaz-fmt/tests/support/layout.rs`. |
| `ERILAZ_FMT_SEEDS` raises the number of generated programs for a deeper search, and cannot lower it. | After a change to the layout rules a search of 60,000 programs needs no edit to the test. | `fmt_props.rs` (`seeds`). |
| A program a deeper search failed on is pinned twice: by its seed, and by a fixed program cut down to the cause. | A seed names its program only while the generator writes the same one for it; the fixed program holds the defect itself. A reduction also shows what the defect is: five seeds were one off-by-one at exactly 100 columns, and one seed was every chain behind an operand that breaks. | `fmt_props.rs` (`FOUND_BY_A_DEEPER_SEARCH`); `fmt_tests.rs` (`GOLDEN`, the block that names the search); `doc.rs` unit tests. |
| A run over many cases names every case that fails, up to 64, and does not stop a thread at its first. | A thread that stopped at its first failure hid the failures behind it. The second search of 1,000,000 ran on four threads and ended at its fourth failure, near seed 295,000: it had searched under a third of what it was asked. | `tests/support/par.rs` (`in_parallel`). |
| The suite is validated by mutation: each rule of the layout is broken in turn, and the suite must fail. | A test that passes on a broken rule proves nothing about the rule. | 17 mutations of `doc.rs`, `printer.rs` and `runes.rs`, all caught, on the sources before the lint fixes of round 4. The script is `scripts/mutate_fmt.py`. |
| The table of `SPEC.md` 2.10 is tested against the code over every code point, and the lexer is tested with every character of the set in eleven places of a file: alone, between tokens, in a name, after the last token, in a string, after an escape in a string, in a raw string, in a line comment, in a block comment, in a nested one, and after an earlier lexical error. | 4,256 characters in 11 places is 46,816 files, lexed in well under a second. A sample would test the characters someone thought of, which is how the first list came to have holes. | `erilaz-lexer/tests/lexer_tests.rs` (`a_character_that_cannot_be_seen_is_rejected_wherever_it_stands`); `erilaz-core/src/diag.rs` (`the_hidden_characters_are_those_of_the_table_of_spec_md`). |
| Every limit is tested at its exact boundary: N is accepted and N+1 is the error, for every way the code can reach it. | "Deep input fails" lets an off-by-one or a construct that is not counted through. The parser's test covers thirteen ways of recursing on a thread with a quarter of the stack of the host. | `erilaz-syntax/tests/parser_tests.rs` (`nesting_is_limited_exactly`). |
| Ill-typed programs live in `crates/erilaz/tests/ill_typed/` with their exact expected stderr; each one would print a sentinel if it ran. | Exact text is a stronger check than "some error". | That directory. |
| Examples are driven by `examples/MANIFEST`. | One list serves the verify script and the test. | `examples/MANIFEST`. |
| `scripts/verify.sh` runs every check, reports all failures, and exits nonzero if any failed. | One run shows everything that is broken. | `scripts/verify.sh`. |

## Identity

| Choice | Reason | Isolated in |
|---|---|---|
| The color of the language is `#948810`, golden lichen. It is the color for the logo, the README and, later, the `color` field of a GitHub Linguist entry. | The owner, 2026-12-22. Lichen grows on runestones. Of the 726 colors in Linguist's `languages.yml` on that day none is the same; the nearest is Jai (`#ab8b4b`), 10.5 away by CIEDE2000, and the nearest widely used language is Java, 17.1 away. Contrast is 3.6:1 on white and 5.2:1 on GitHub's dark background (`#0d1117`): enough for a dot or a bar, too low for body text. | This row, the README, and `docs/assets/`. |
| A dark red (`#B0351C`, after the red lead found on painted runestones) was considered first and dropped. | Blood asks Linguist for `#cf1020` (github-linguist/linguist#8427, a draft on 2026-12-22), 6.9 away. | Not in the tree. |
| No Linguist entry is requested yet. | Linguist asks for at least 2,000 indexed files with the extension in the last year, forks excluded. `.erz` was unclaimed there on 2026-12-22. | Not in the tree. |

## Owner review

The default decisions of brief section 3, copied so each is easy to revisit. The status column says what the tree holds today.

| # | Default | Status | Where |
|---|---|---|---|
| 1 | Alias spelling: the rune's first Unicode name, lowercased; all 24 aliases reserved. | implemented | `erilaz-core/src/runes.rs` |
| 2 | Closed identifier alphabet: Elder runes, then digits and `_`; no bare Latin identifiers; position tells types from values. | implemented | `erilaz-lexer`, grammar section 4 |
| 3 | Rune escape `\fib`; one-to-one keymap; `c` and `v` are errors; no digraphs. | implemented | `erilaz-lexer`, `core::runes::keys_to_runes` |
| 4 | Keyword boundary: longest match; a missing-space suggestion for an unbound identifier that starts with a keyword rune. | implemented | Lexer identifier rule, checker E2001 |
| 5 | Younger hex prefix `0y`. | implemented | Lexer number rule |
| 6 | Canonical saved form is runes; `fmt` and `fmt --ascii`; identifiers, string and comment bytes, and literal radix never change. | implemented; the deep search of the formatter is in `PROGRESS.md` | `erilaz-fmt` |
| 7 | Type surface: `Int`, `Float`, `Bool`, `Str`, `Unit`, `List`, `Map`, `Option`, `Result`, `Json`, and by amendment 4 `Bytes`, `Path` and `Sealed`; structs, enums with payloads, exhaustive `mannaz`; no user generics. | implemented | `erilaz-checker` |
| 8 | Integer overflow and division by zero are runtime errors. | implemented | `erilaz-runtime/src/interp.rs` (`integers`) |
| 9 | Value semantics; immutable unless `uruz`; no shared mutable references; closures capture by value. Cycles are impossible (SPEC 10.3). | implemented | `erilaz-runtime/src/value.rs` |
| 10 | Threat model: a trusted script over hostile input; a hostile script is out of scope. | stated in `SPEC.md` section 13 and in the README | `README.md` |
| 11 | Privilege: deny by default; stdout, stderr and stdin only; `--allow-read`, `--allow-write`, `--allow-env`; the REPL has the same default; no network, processes or FFI. By amendment 6, `--max-steps`, `--max-memory` and `check --grants`. | implemented | `erilaz-capability` |
| 12 | ASCII punctuation; runic punctuation U+16EB to U+16ED reserved and unused. | implemented | Lexer, E0006 |

## Blocked

Nothing. No decision of brief section 2 or section 3 has failed to implement as written.
