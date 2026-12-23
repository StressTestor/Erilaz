# Erilaz v0 specification

ᛖᚱᛁᛚᚨᛉ (Erilaz) is a statically typed programming language written in Norse runes.
This file is the normative specification of v0. It is written in ASCII. Where an
identifier appears in backticks with a leading backslash (`\fib`) that is the ASCII
keyboard form; the rune form is `ᚠᛁᛒ`.

Source files end in `.erz`. The pipeline order is fixed: **lex, parse, type-check,
interpret**. A program that fails any of the first three stages never runs.

## 1. Status

* The owner's fixed decisions (section 2 of the brief) and default decisions (section 3
  of the brief) are implemented as written, with the amendments that section 10 of the
  brief records. Choices the brief leaves open are recorded in `DECISIONS.md`.
* Every table marked *normative* is tested against the code by
  `cargo test -p erilaz --test spec_tables`.

## 2. Lexical structure

### 2.1 Source encoding

A source file is UTF-8. Invalid UTF-8 is error E0001 and names the first bad byte. A
single U+FEFF byte order mark is allowed at the start of a file and is ignored. Line
endings are LF or CRLF. A carriage return that no line feed follows is E0015 (2.10). A
source file may be at most `max_source_bytes` bytes (E0014).

### 2.2 Whitespace and comments

Space, tab and line endings are whitespace between tokens. Any other white space
character, such as U+00A0, is error E0003.

* `#` starts a comment that runs to the end of the line.
* `/*` starts a block comment. Block comments nest: `/* a /* b */ c */` is one comment.
  A block comment that is not closed is error E0013.

The bytes inside a comment are never changed by any tool.

### 2.3 Elder Futhark alphabet

Identifiers and keywords are written with the 24 runes of the Elder Futhark table in
section 3. Any other codepoint of the Unicode Runic block (U+16A0 to U+16FF) inside an
identifier is error E0006 and the diagnostic names the codepoint. The three runic
punctuation marks U+16EB, U+16EC and U+16ED are reserved and unused; they are also
E0006, with a note saying so.

### 2.4 Identifiers

An identifier is one or more Elder runes. After the first rune it may also contain ASCII
digits and `_`. Bare Latin letters are never identifiers and are never turned into
runes.

In ASCII form an identifier is written as `\` followed by the escape keys of section 3
in order, plus digits and `_` after the first key. The keymap is one-to-one in both
directions. There are no digraphs: `\x` is the rune ᚦ and `\th` is two runes, ᛏᚺ.

Errors:

* E0004: a bare Latin word that is not an ASCII alias, for example `foo` or `Foo`.
* E0005: an invalid escape. `\` must be followed by at least one escape key. A digit or
  `_` may not come first, and the letters `c` and `v` are not keys at all.
* E0004: `\` directly after an identifier. `ᚠ\fib` is two identifiers run together;
  write `ᚠ \fib` or use one spelling for the whole name.
* E0008: an escape that names exactly one rune and that rune is a keyword, for example
  `\g`. A one-rune identifier cannot be a keyword.

### 2.5 Keywords and reserved words

Every keyword is exactly one Elder rune. Its ASCII alias is the rune's name from the
table in section 3, lowercased. An alias is recognized only as a complete word: it must
be followed by white space, a delimiter, a comment or the end of the file. An alias
immediately followed by a rune, a digit or `_` is E0004.

The alias **is** the keyword's spelling on a keyboard. The keyword written ᚷ is written
`gebo`, and `raido` is the loop. The English words this document uses for what a keyword
does (return, if, let) are prose only. They are not words of the language: writing one
is E0004.

All 24 aliases are reserved words. Nine of them are not bound to a keyword in v0 and are
error E0007 when used.

**Keyword boundary.** The lexer takes the longest match. A rune run is one identifier,
and a keyword rune is a keyword only when it is a complete one-rune token. `ᚷ ᚠᛁᛒ` is
`return fib`. `ᚷᚠᛁᛒ` is a single four-rune identifier. A one-rune identifier that
equals a keyword rune is unavailable. When an identifier that starts with a keyword rune
is not bound, the checker's diagnostic suggests the missing space (E2001).

### 2.6 Integer literals

| Form | Example | Value |
|---|---|---|
| Decimal | `255`, `1_000` | 255, 1000 |
| Hexadecimal | `0xff`, `0xFF` | 255 |
| Younger hex | `0yᛦᛦ` | 255 (`ᛦ` is F, so `0yᛦᛦ` is 0xFF). See the table in section 3. |

The Younger hex digits are the long-branch forms of the Younger Futhark in the
table of section 3. **This 0 to F mapping is a design convention of Erilaz. It is not a
historical fact about the Younger Futhark, and it is not an instruction encoding: Erilaz
has no bytecode.** The `0y` prefix is mandatory because nine of the sixteen runes share
a codepoint with an Elder rune.

Rules:

* A leading `0` may be followed only by `x`, `y`, `.` or the end of the number. `01` is
  E0009.
* Underscores may separate two digits. They may not be leading, trailing or doubled.
* A prefix must be followed by at least one digit of its kind. `0x` alone, or `0yᚨ`
  (an Elder rune that is not a Younger digit), is E0009.
* A number may not be followed by a letter, `_` or rune. `12abc` is E0009.
* An `Int` is a 64-bit signed integer. A literal that does not fit is E0010. There is no
  literal for the minimum value; use `\min_int()`. Negative values are written with the
  unary `-` operator.

### 2.7 Float literals

A float literal is a digit group with a fraction or an exponent: `1.5`, `0.25`, `1e10`,
`2.5e-3`. Underscores follow the same rule as for integers. A float that overflows to
infinity is E0011. A `Float` is an IEEE 754 64-bit binary float.

A `.` is part of a number only when a digit follows it, so `5.` is the integer `5`
followed by a field access.

### 2.8 Strings

A string literal is `"` … `"` with these escapes: `\\`, `\"`, `\n`, `\t`, `\r`, `\0`
and `\u{hex}` with one to six hex digits. `\u{...}` may not name a surrogate or a value
above U+10FFFF. Any other escape is E0012. A string may not contain a bare line ending
(E0012); write `\n` instead. Of the control characters only the tab may stand in a
string as itself, and no character that cannot be seen may (2.10): each is written as
an escape, `\u{1b}` or `\u{200d}`, which a reader sees.

A raw string is `` ` `` … `` ` ``. It has no escapes and may span lines. It may not
contain a backtick. It has no way to hold a character that 2.10 rejects.

A `Str` is UTF-8 text. Lengths and indices count code points.

### 2.9 Operators and delimiters

All operators and delimiters are ASCII:

```
(  )  {  }  [  ]  ,  ;  :  .  _  |  ->  =>  =  ==  !=  <  <=  >  >=
+  -  *  /  %  &&  ||  !  "  `  #  /*  */
```

`||` is the operator *or* in infix position and an empty parameter list in prefix
position (`|| body`). `|` alone is only a closure delimiter. Any other ASCII character
is E0003.

### 2.10 Characters that cannot be seen

Nothing in a source file is invisible to its reader. A character of the table below is
an error wherever it stands: between tokens, in a name, in a string, in a raw string and
in a comment. The whole file is checked before any token is read, and the diagnostic
points at the character.

Four of them have a place. The tab (U+0009) and the line feed (U+000A) stand anywhere.
The carriage return (U+000D) stands only before a line feed, as the two are one line
ending: alone it sends a terminal back to the start of the line, where what follows it
is written over what came before. The byte order mark (U+FEFF) stands only as the first
character of the file.

| Code points | What they are |
|---|---|
| U+0000 to U+001F | the control characters; the tab and the line endings have their place |
| U+007F to U+009F | delete, and the second set of control characters |
| U+00AD | soft hyphen |
| U+034F | combining grapheme joiner |
| U+061C | Arabic letter mark, a bidirectional control |
| U+115F to U+1160 | Hangul fillers |
| U+17B4 to U+17B5 | Khmer inherent vowels |
| U+180B to U+180F | Mongolian variation selectors and vowel separator |
| U+200B to U+200F | zero-width space, non-joiner and joiner; two bidirectional marks |
| U+2028 to U+202E | line separator, paragraph separator; five bidirectional controls |
| U+2060 to U+206F | word joiner and invisible operators; four bidirectional isolates; deprecated format characters |
| U+3164 | Hangul filler |
| U+FE00 to U+FE0F | variation selectors |
| U+FEFF | byte order mark; it has its place at the start of the file |
| U+FFA0 | halfwidth Hangul filler |
| U+FFF0 to U+FFFB | reserved, and the interlinear annotation characters |
| U+13430 to U+1343F | Egyptian hieroglyph format controls |
| U+1BCA0 to U+1BCA3 | shorthand format controls |
| U+1D173 to U+1D17A | musical format controls |
| U+E0000 to U+E0FFF | tag characters, variation selectors, and reserved |

The table is normative and tested against the code. It is the set the Unicode Character
Database gives, the same in versions 16.0 and 17.0, for: the control characters (general
category Cc); the format characters (Cf) other than the marks written before a number
(Prepended_Concatenation_Mark, such as U+0600, which are seen); the line and paragraph
separators (Zl, Zp); and every Default_Ignorable_Code_Point, with the code points
reserved for more of them. It is 4,260 code points.

* A **bidirectional control** is E0002: U+061C, U+200E, U+200F, U+202A to U+202E and
  U+2066 to U+2069. It can make code read differently from how it runs.
* Any other character of the table is E0015.
* In a string each of them is written as an escape: `"\u{200d}"` is a string of one
  zero-width joiner, and its reader sees that it is. A raw string and a comment have no
  escapes, and so cannot hold one. An emoji that needs a variation selector or a joiner,
  and the zero-width non-joiner of Persian, are written with escapes for that reason.
* The rule is about what cannot be seen, not about what looks like something else. A
  no-break space in a string, and a Cyrillic letter that looks like a Latin one, are
  seen, and are allowed. Between tokens such a space is E0003 (2.2).

When a tool echoes source or input in a diagnostic it prints each of these characters
as `\u{hex}`, and the tab and the line endings as `\t`, `\n` and `\r`, so a deceptive
character cannot be printed invisibly.

## 3. Token table (normative)

Elder Futhark: identifiers and keywords. An alias in this table is the ASCII spelling
of a keyword: `gebo` and ᚷ are the same keyword. The next column gives the English word
this document uses for it in prose. `—` marks an alias that is reserved and not yet
bound.

| Rune | Codepoint | ASCII alias | Escape key | English name | Meaning |
|---|---|---|---|---|---|
| ᚠ | U+16A0 | `fehu` | `f` | `fn` | function declaration |
| ᚢ | U+16A2 | `uruz` | `u` | `mut` | mutable binding |
| ᚦ | U+16A6 | `thurisaz` | `x` | — | reserved |
| ᚨ | U+16A8 | `ansuz` | `a` | `enum` | enum declaration |
| ᚱ | U+16B1 | `raido` | `r` | `loop` | loop: `raido c {…}`, `raido x ingwaz xs {…}`, `raido {…}` |
| ᚲ | U+16B2 | `kauna` | `k` | `continue` | next iteration |
| ᚷ | U+16B7 | `gebo` | `g` | `return` | return from the current function |
| ᚹ | U+16B9 | `wunjo` | `w` | — | reserved |
| ᚺ | U+16BA | `haglaz` | `h` | — | reserved |
| ᚾ | U+16BE | `naudiz` | `n` | `false` | Boolean false |
| ᛁ | U+16C1 | `isaz` | `i` | `if` | conditional |
| ᛃ | U+16C3 | `jeran` | `j` | — | reserved |
| ᛇ | U+16C7 | `iwaz` | `y` | — | reserved |
| ᛈ | U+16C8 | `pertho` | `p` | — | reserved |
| ᛉ | U+16C9 | `algiz` | `z` | — | reserved |
| ᛊ | U+16CA | `sowilo` | `s` | `struct` | struct declaration |
| ᛏ | U+16CF | `tiwaz` | `t` | `true` | Boolean true |
| ᛒ | U+16D2 | `berkanan` | `b` | `break` | leave the innermost loop |
| ᛖ | U+16D6 | `ehwaz` | `e` | `else` | conditional alternative |
| ᛗ | U+16D7 | `mannaz` | `m` | `match` | pattern match |
| ᛚ | U+16DA | `laukaz` | `l` | `let` | binding |
| ᛜ | U+16DC | `ingwaz` | `q` | `in` | separator of `raido x ingwaz xs` |
| ᛞ | U+16DE | `dagaz` | `d` | — | reserved |
| ᛟ | U+16DF | `othalan` | `o` | — | reserved |

Younger Futhark, long-branch forms: digits for `0y` literals only.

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

## 4. Grammar

EBNF. Punctuation in quotes is a terminal. Keywords are written in their ASCII alias
form in quotes. `IDENT`, `INT`, `FLOAT`, `STRING` and `RAW` are the lexical classes of
section 2. `[ ]` is option and `{ }` is repetition.

```ebnf
(* A file, and one entry of the REPL. A keyword is written as its ASCII alias. *)
source = { top } ;                          (* a file *)
chunk  = { top } [ expr ] ;                 (* a REPL entry; its last expr has no ";" *)
top    = fn_decl | struct_decl | enum_decl | stmt ;

(* Declarations: only at the top level *)
fn_decl     = "fehu" IDENT "(" [ param { "," param } [ "," ] ] ")" "->" type block ;
param       = IDENT ":" type ;
struct_decl = "sowilo" IDENT "{" [ field { "," field } [ "," ] ] "}" ;
field       = IDENT ":" type ;
enum_decl   = "ansuz" IDENT "{" [ variant { "," variant } [ "," ] ] "}" ;
variant     = IDENT [ "(" [ type { "," type } [ "," ] ] ")" ] ;

(* Statements. "laukaz" is let, "uruz" is mut. *)
block       = "{" { stmt } [ tail ] "}" ;   (* tail is the value of the block *)
stmt        = let_stmt | assign_stmt | expr ";" | block_form_expr ;
tail        = block_form_expr | expr ;      (* no ";" *)
let_stmt    = "laukaz" [ "uruz" ] ( IDENT | "_" ) [ ":" type ] "=" expr ";" ;
assign_stmt = lvalue "=" expr ";" ;
lvalue      = IDENT { "." IDENT | "[" expr "]" } ;
block_form_expr = if_expr | match_expr | loop_expr ;

(* Expressions. "gebo" is return, "berkanan" is break, "kauna" is continue,
   "tiwaz" is true and "naudiz" is false. *)
expr     = "gebo" [ expr ] | "berkanan" | "kauna" | or_expr ;
or_expr  = and_expr { "||" and_expr } ;
and_expr = cmp_expr { "&&" cmp_expr } ;
cmp_expr = add_expr [ cmp_op add_expr ] ;
cmp_op   = "==" | "!=" | "<" | "<=" | ">" | ">=" ;
add_expr = mul_expr { ( "+" | "-" ) mul_expr } ;
mul_expr = unary { ( "*" | "/" | "%" ) unary } ;
unary    = ( "-" | "!" ) unary | postfix ;
postfix  = atomic { call_tail | index_tail | field_tail } ;
call_tail   = "(" [ expr { "," expr } [ "," ] ] ")" ;
index_tail  = "[" expr "]" ;
field_tail  = "." IDENT ;
atomic   = INT | FLOAT | STRING | RAW | "tiwaz" | "naudiz"
         | "(" ")"                               (* Unit *)
         | "(" expr ":" type ")"                 (* type ascription *)
         | "(" expr ")"
         | "[" [ expr { "," expr } [ "," ] ] "]" (* list *)
         | "{" [ map_entry { "," map_entry } [ "," ] ] "}"   (* map *)
         | IDENT
         | closure | if_expr | match_expr | loop_expr | block ;
map_entry = expr ":" expr ;
closure  = ( "||" | "|" [ closure_param { "," closure_param } [ "," ] ] "|" )
           [ "->" type ] body ;
closure_param = IDENT [ ":" type ] ;
body     = block | expr ;
if_expr  = "isaz" expr block [ "ehwaz" ( if_expr | block ) ] ;
match_expr = "mannaz" expr "{" [ match_arm { "," match_arm } [ "," ] ] "}" ;
match_arm = pat "=>" arm_body ;      (* the "," may be left out when arm_body is a block_form_expr *)
arm_body = block_form_expr | expr ;
loop_expr = "raido" block                                   (* forever *)
          | "raido" expr block                              (* while the expression is true *)
          | "raido" ( IDENT | "_" ) "ingwaz" expr block ;   (* for each element, code point or key *)

(* Patterns *)
pat = "_" | IDENT | INT | FLOAT | STRING | RAW | "tiwaz" | "naudiz"
    | "-" INT | "-" FLOAT | "(" ")" | IDENT "(" [ pat { "," pat } ] ")" ;

(* Types. A name in type position must resolve to a type. *)
type  = "(" ")" [ "->" type ]
      | "(" type { "," type } ")" "->" type
      | IDENT [ "<" type { "," type } ">" ] ;
```

Constraints the EBNF does not show:

* **Types and values are told apart by position.** Runes have no case, so the grammar
  fixes where each kind of name may appear: after `:`, after `->`, inside `<…>` and in
  the parameter lists of types, a name must be a type. Everywhere else it must be a
  value.
* An expression statement may not start with `{`: that is E1001. A map literal must be
  bound, passed, returned or parenthesized.
* **`{ … }` where a value is expected.** `{ }` is an empty map. Otherwise the first item
  decides, and no lookahead is needed: followed by `:` it is the key of a map entry
  (`{ k: v, "k": w }`), and anything else is the first statement of a block whose value
  is that of its last expression (`{ laukaz \x = 1; \x + 1 }`). A map literal that is the
  first statement of such a block needs parentheses, as anywhere else.
* The `;` after an expression statement may be left out only for a block-form
  expression: `isaz` (if), `mannaz` (match) or `raido` (loop). A `laukaz` statement or
  an assignment always ends with `;`, except as the last statement of a REPL entry.
* A block-form expression that is the last thing in a block, with no `;`, is the value of
  the block. With `;` its value is dropped.
* `raido \x ingwaz \e { … }` is a for-each loop. `raido \x { … }` is a while loop whose
  condition is the variable `\x`. `ingwaz` (in) is a keyword, so the two cannot be
  confused.
* The operand of `gebo` (return) is present when the next token can begin an expression.
* `ehwaz` (else) is followed by a block or by another `isaz`, by nothing else.
* A parenthesized type must be a function type: `(Int)` alone is E1001.
* Items (`fehu`, `sowilo`, `ansuz`) are allowed only at the top level (E1005). An item is
  not a statement: a `;` after one is E1001, as a lone `;` is anywhere.
* The target of an assignment must be a name, a field or an index (E1004). A name in
  parentheses is not a place: `(\x) = 1` is E1004.
* An assignment is a statement, never an expression: `\ff(\x = 1)` is E1001.
* Postfix operators do not apply to a block-form expression or to a block:
  `isaz … { }.x` is E1001. Parenthesize first: `(isaz … { }).x`.

### 4.1 Operator precedence

From loosest to tightest binding:

| Level | Operators | Associativity |
|---|---|---|
| 1 | `\|\|` | left |
| 2 | `&&` | left |
| 3 | `==` `!=` `<` `<=` `>` `>=` | not associative: `a < b < c` is E1001 |
| 4 | `+` `-` | left |
| 5 | `*` `/` `%` | left |
| 6 | unary `-` `!` | right |
| 7 | call `()`, index `[]`, field `.` | left |

A comparison does not chain: `a < b < c` is E1001. Erilaz has no generic call syntax,
so `<` after a name is always the operator.

## 5. Names, scopes and visibility

There are two namespaces: **types** (struct and enum names and the built-in type names)
and **values** (functions, bindings, enum variants, struct constructors, built-in
functions). The same identifier may be a type and a value only through a struct, whose
name is also its constructor.

* A block opens a scope. A `laukaz` binding, parameters, loop variables and pattern bindings live in
  the innermost scope. A new binding may shadow an older one, in the same scope or an
  outer one.
* A name must be declared before it is used, top to bottom. A `laukaz` binding is visible
  from its own declaration onward.
* Functions, structs and enums are hoisted: each may be used above its declaration, and
  they may refer to each other in any order. The body of a function sees only the
  top-level `laukaz` bindings declared above it.
* A function may be named in a statement only when every binding it can come to use has a
  value there, its own and those of the functions it calls. A call above such a binding
  is E2001.
* Within one file a name may be declared once in each namespace (E2002). A user
  declaration may shadow a built-in function name; it does so for the code below it.
  The built-in type names may not be redefined.
* Field names are unique inside a struct. Enum variant names are unique in the whole
  value namespace, because variants are written without qualification.
* `_` is a wildcard. `laukaz _ = e;` evaluates `e` and drops the value.
* In the REPL, each entry is a new outer scope: a later entry may redefine a name, and
  the new definition applies to later entries only.

## 6. Types

### 6.1 Built-in types

| Type | ASCII | Rune | Meaning |
|---|---|---|---|
| `Int` | `\int` | ᛁᚾᛏ | 64-bit signed integer |
| `Float` | `\float` | ᚠᛚᛟᚨᛏ | IEEE 754 64-bit binary float |
| `Bool` | `\bool` | ᛒᛟᛟᛚ | `tiwaz` or `naudiz` (true or false) |
| `Str` | `\str` | ᛊᛏᚱ | UTF-8 text |
| `Unit` | `\unit` or `()` | ᚢᚾᛁᛏ | the only value is `()` |
| `List<T>` | `\list<T>` | ᛚᛁᛊᛏ | ordered, indexed from 0 |
| `Map<K, V>` | `\map<K, V>` | ᛗᚨᛈ | keys in insertion order; `K` is `Int`, `Str` or `Bool` |
| `Option<T>` | `\option<T>` | ᛟᛈᛏᛁᛟᚾ | `\none` or `\some(value)` |
| `Result<T, E>` | `\result<T, E>` | ᚱᛖᛊᚢᛚᛏ | `\ok(value)` or `\err(error)` |
| `Json` | `\json` | ᛃᛊᛟᚾ | free-form JSON (section 12) |
| `Bytes` | `\bytes` | ᛒᛇᛏᛖᛊ | a string of bytes (6.4) |
| `Path` | `\path` | ᛈᚨᛏᚺ | the name of a file or a directory (6.4) |
| `Sealed` | `\sealed` | ᛊᛖᚨᛚᛖᛞ | a secret (6.4) |
| `(A, B) -> R` | `(A, B) -> R` | | function type |

`Option` and `Result` are built-in enums. `\none`, `\some`, `\ok` and `\err` are their
variants and behave exactly like the variants of a user enum. There is no null. There is
no `any`.

### 6.2 User types

```erz
sowilo \point { \xx: \int, \yy: \int }   /* construct with \point(3, 4) */
ansuz \hue { \red, \green, \blue }   /* unit variants */
ansuz \shape { \dot, \box(\int, \int), \ring(\float) }   /* variants with payloads */
```

* A struct has one constructor: its name, called with the fields in declaration order.
* An enum variant with no payload is a value of the enum type. A variant with a payload
  is a constructor function.
* User types are nominal: two structs with the same fields are different types.
* Fields, payloads, and the arguments of `List`, `Map`, `Option` and `Result` may use any
  declared type.
* **Type recursion.** A type may refer to itself only through `List`, `Map`, `Option`,
  `Result`, `Json` or a function type. A cycle that goes only through struct fields and
  enum payloads, such as `A` holding a `B` that holds an `A`, is E2012: no value of such
  a type could be built.
* **Type depth.** The nesting of type arguments and of struct fields through struct
  fields is at most `max_type_depth` (E2012).
* There are no user-defined generics. `List`, `Map`, `Option`, `Result` and the function
  type are the only parametric types.

### 6.3 Map keys

A `Map` key type is `Int`, `Str` or `Bool` (E2015). Keys compare by value.

### 6.4 Bytes, Path and Sealed

Three built-in types are there for what they refuse. Each keeps one kind of value apart
from text, so that the place where text turns into it, or it into text, is a call that a
reader can search for.

**`Bytes`** is a string of bytes: what a file holds, what a digest takes and what it
gives. It is not text. It becomes text by a decoding that is named (`\to_text`, `\hex`,
`\base64`), and text becomes bytes by an encoding that is named (`\to_bytes`,
`\parse_hex`, `\parse_base64`). There is no literal for it.

* `a + b` joins two byte strings. `b[i]` is the byte at index `i`, an `Int` from 0 to
  255. `==` and `!=` compare. A `raido` loop over a byte string goes through its bytes.
  `\length`, `\get` and `\segment` take one.
* It has no order (`<` is E2013) and no JSON form (E2014): a script that puts bytes into
  JSON says which encoding it means.

**`Path`** is the name of a file or a directory. Every function of the standard library
that touches a file takes a `Path`, and none takes a `Str`. A `Path` comes from three
places only:

* A string literal written where a `Path` is expected (7.2):
  `\read_text("data/in.json")`. The literal is the script's own text.
* `\to_path(\text)`, which gives a `Result`. It is the way in for a text that the
  script was given: an argument, a line of input, a name out of a JSON document.
* `\join_path(\base, \name)`, which gives a `Result`. The path it gives lies below
  `\base`, by the rule that follows.

So a text from input reaches the file system only through a call that can refuse it.

* The text of a `Path` is never empty and holds no control character (U+0000 to U+001F,
  U+007F to U+009F). `\to_path` and `\join_path` give `\err` for such a text. A string
  literal that breaks the rule where a `Path` is expected is E2017.
* `\join_path(\base, \name)` takes `\name` as one or more parts with `/` between
  them, and gives `\err` unless every part is a name of its own: `\name` is not empty,
  no part is empty, `.` or `..`, and there is no backslash in it. So `\name` does not
  begin with `/`, and cannot climb out of `\base`. The result is the text of `\base`, a
  `/` unless `\base` ends with one, and `\name`.
* Both are rules about the text. Neither looks at the file system: a link below
  `\base` can lead out of it, and what the script may touch is decided by its grants
  (section 13), which do follow links.
* `==` and `!=` compare the text, exactly. A `Path` has no order, no `+` and no JSON form
  (E2014): a path read out of JSON goes through `\to_path`.

**`Sealed`** holds the bytes of a secret: a token, a key, a password. It is made by
`\seal` from a text or from bytes, or by `\sealed_setting`, which reads a variable of
the environment without the value ever being a `Str` of the program.

* It cannot be shown. Its display is `<sealed>` wherever it stands (10.4), so `\str`,
  `\println`, the REPL and a runtime diagnostic print nothing of it.
* It cannot be compared with `==` or `!=`, and neither can a type that holds one
  (E2013). `\same(\a, \b)` compares two of them, and reads every byte of both whatever
  it finds: it does not stop at the first difference.
* It has no JSON form, and neither has a type that holds one (E2014).
* `\keyed_sha256(\key, \data)` uses a sealed key as it is.
* `\unseal` gives the bytes back. It is the one way out, and the value it gives is an
  ordinary one: from there on the script answers for it.

What is not promised: the memory of the process is not wiped when a sealed value is
dropped, and nothing but `\same` is written with the time it takes in mind.

## 7. Typing rules

### 7.1 Declarations

Every function (`fehu`) declares the type of each parameter and its return type with `->`. The
declared return type is mandatory, also for functions that return `()`.

### 7.2 Local inference

Bindings, arguments and closures are inferred locally; nothing is inferred across a
function signature. The checker works in two modes. In *check* mode it knows the type a
context expects; in *infer* mode it computes a type.

* A binding with an annotation checks its initializer against the annotation. Without one
  it infers the initializer's type and gives that type to the binding.
* The expected type flows into: both branches of an `isaz`, every arm of a `mannaz`, the
  value of a block, the operand of `gebo`, each argument of a call, and the body of a
  closure.
* The built-in parametric types introduce type variables. `\some(1)` is
  `Option<Int>`; `[a, b]` is `List<T>` with `T` taken from the first element and the
  other elements checked against it.
* Two types that must agree are **unified**. Unification fails with E2003 when two
  different concrete types meet, and with E2003 when a type would contain itself
  (a binding `xs = [xs]`).
* A type variable that is still unknown when its statement is complete is E2006. This
  happens for `\none`, `[]`, `{}` and a closure parameter without an annotation when no
  context supplies the type. Annotate the binding, or ascribe the expression:
  `(\none: \option<\int>)`.
* Equality of types is exact. There is no subtyping and no conversion between `Int` and
  `Float`.
* **A string literal where a `Path` is expected is a `Path`.** When the type the context
  expects is known to be `Path`, a string or a raw string literal is checked as a path:
  it has type `Path`, and its text must be one (6.4, E2017). Everywhere else a string
  literal is a `Str`. Only a literal does this: a `Str` in a binding is never a `Path`,
  and passing one where a `Path` is expected is E2003, with a note that names `\to_path`.

### 7.3 Expressions

| Expression | Rule | Type |
|---|---|---|
| `n`, `s`, `()`, `tiwaz`, `naudiz` | — | `Int`, `Str`, `Unit`, `Bool` |
| `[a, b]` | all elements have one type | `List<T>` |
| `{k: v}` | all keys one key type, all values one type | `Map<K, V>` |
| `-x` | `x` is `Int` or `Float` | type of `x` |
| `!x` | `x` is `Bool` | `Bool` |
| `a && b`, `a \|\| b` | both `Bool` | `Bool` |
| `a + b` | `Int`, `Float`, `Str`, `Bytes` or `List`, both the same | that type |
| `a - b`, `a * b` | `Int` or `Float` | that type |
| `a / b`, `a % b` | `Int` or `Float` | that type |
| `a == b`, `a != b` | both the same type, and it supports equality | `Bool` |
| `a < b` and the rest | `Int`, `Float` or `Str`, both the same | `Bool` |
| `a[i]` | `a` is `List<T>` and `i` is `Int`, or `a` is `Bytes` and `i` is `Int`, or `a` is `Map<K, V>` and `i` is `K` | `T`, `Int` or `V` |
| `a.f` | `a` is a struct with field `f` | type of the field |
| `f(a, b)` | `f` has a function type; each argument checks against its parameter | return type |
| `C(a, b)` | `C` is a struct or a variant; the arguments check against its fields | the struct or enum type |
| `v` | `v` is a variant without payload | the enum type |
| `x.f(a)` | method call, see 7.6 | |
| `\|x: T\| e` | see 7.5 | function type |
| `(e: T)` | `e` checks against `T` | `T` |
| `isaz c { a } ehwaz { b }` | `c` is `Bool`; `a` and `b` unify | type of the branches |
| `isaz c { a }` | `a` is `()` | `()` |
| `mannaz e { … }` | see section 8 | one type for every arm |
| `raido … { … }` | condition is `Bool` | `()` |
| `{ … e }` | — | type of `e`, or `()` without a tail |
| `gebo e`, `berkanan`, `kauna` | see 7.7 | `never` |

**Equality.** A type supports `==` and `!=` unless it contains a function type or
`Sealed` (E2013). **Ordering.** `<`, `<=`, `>` and `>=` are defined for `Int`, `Float`
and `Str` only (E2013). Strings compare by code point.

### 7.4 Assignment

`place = e;` stores `e` in a place: a name, or a field or index path that starts at a
name. The type of `e` must be the type of the place.

* The name at the root must be declared with `uruz` (mutable) (E2010).
* Parameters are immutable. Make a local copy: `laukaz uruz x = x;`.
* A value passed to a function belongs to that call. Changing it never changes the
  caller's value.
* A variable captured by a closure is read-only inside the closure (E2010).
* `m[k] = v` on a map inserts or overwrites the key.

### 7.5 Closures

A closure is a function value: `|\xx: \int| \xx * 2`, `|\aa, \bb| { \aa + \bb }`, `|| 1`.

* Each parameter has an annotated type, or takes its type from the function type the
  context expects, as an argument of `\map` or the right side of an annotated binding.
  Otherwise it is E2006.
* The return type is the type of the body, unless declared with `->`.
* Closures capture by value (section 10).

### 7.6 Method calls

`x.f(a)` is a call of `f` with `x` as its first argument, unless the type of `x` is a
struct with a field `f`, in which case the field's value is called. So any function whose
first parameter matches a value can be written as a method of that value:
`\xs.\length()` is `\length(\xs)`. Name resolution is the ordinary one: a local binding
named `f` shadows a top-level `f`.

### 7.7 Control expressions

`gebo e` (return) has type `never` and must agree with the return type of the enclosing
function or closure. `gebo` alone returns `()`. `berkanan` (break) and `kauna`
(continue) have type `never` and must be inside a loop. Each of them outside its
construct is E2011.

`never` is the type of an expression that cannot produce a value. It unifies with every
type, so a branch that ends in `gebo` fits anywhere. It cannot be written in a program.

A block whose last statement is `gebo`, `berkanan` or `kauna`, or an `isaz` or `mannaz`
whose branches all end that way, has type `never`. Otherwise a block without a tail has
type `()`.

### 7.8 Diverging built-ins

`\exit` is declared to return `never`.

## 8. Patterns and match

```erz
mannaz \nn {
    0 => \zero(),
    \some(\kk) => \kk,
    \red => 1,
    _ => 2,
}
```

| Pattern | Matches |
|---|---|
| `_` | anything |
| a name | anything, and binds it |
| `n`, `s`, `1.5`, `tiwaz`, `naudiz`, `()` | one value, by `==` |
| `V(p, q)` | variant `V` of an enum, or a struct, with `p` and `q` matching its payloads or fields |
| `v` | a variant without payload, when `v` is such a variant |

A single name is a **binding**, not a comparison, unless it is the name of a variant
without a payload. A string pattern matches a `Str`: a `Bytes`, a `Path` or a `Sealed` is
matched by `_` or by a binding only.

Rules:

* Every pattern has the type of the scrutinee (E2003).
* Arms are tried in order. The first that matches wins.
* **Exhaustive match.** A `mannaz` expression must cover every value of the scrutinee's type
  (E2008): every variant of an enum, both `tiwaz` and `naudiz`, or a `_` or a binding
  for the other types. The diagnostic lists the missing patterns.
* **Reachability.** An arm after one that matches everything is E2009.
* The checker stops with E2016 when proving either property needs more than
  `max_match_work` steps. Add a `_` arm.
* Each arm is its own scope. Its bindings are not visible in other arms or after the
  `mannaz` expression.

## 9. Evaluation semantics

* A file is checked as a whole. If there is any diagnostic, nothing runs. Then its
  top-level statements run in order, top to bottom. Function, struct and enum
  declarations take no run time.
* A call evaluates its callee, then its arguments from left to right, then runs the body
  in a fresh scope with the parameters bound to the arguments.
* Binary operators evaluate the left operand, then the right. `&&` and `||` evaluate the
  right operand only when they need it.
* An assignment evaluates its right side first, then the path of the place from the root
  outward, then stores.
* `mannaz` evaluates its scrutinee once.
* `raido \x ingwaz \e { … }` evaluates `\e` once and iterates over that value: the
  elements of a list, the code points of a string, the bytes of a byte string, or the
  keys of a map. Each iteration binds `\x` afresh.
* `raido \c { … }` tests `\c` before every iteration. `raido { … }` ends with `berkanan`.
  Every loop evaluates to `()`.
* A function ends at its tail value or at `gebo`.
* A loop over a mutable binding iterates the value it saw at the start, because values
  are never shared (section 10).

### 9.1 Runtime errors

A runtime error prints a diagnostic and the call path to it, and exits with code 3.
Nothing of the kind can be caught.

| Error | Code |
|---|---|
| Integer overflow or underflow in `+`, `-`, `*`, unary `-`, `/` or `\abs` | E3001 |
| Integer division or remainder by zero | E3002 |
| List or byte string index out of range; map key absent in `m[k]` | E3003 |
| `\unwrap` or `\must` on `\none` or `\err` | E3004 |
| More nested calls than `max_call_depth`, or more nested evaluations than `max_eval_depth` | E3005 |
| A string, byte string, list or map larger than its limit; `\range` longer than `max_list_len` | E3006 |
| A bad argument: `\insert` outside the list, `\to_int` of a NaN, infinite or out-of-range float, a shift by less than 0 or more than 63 places, an empty `\split` or `\rewrite` separator, a duplicate key in a map literal | E3007 |
| stdout or stderr could not be written | E3008 |
| More steps than the run was given with `--max-steps` (13.1) | E3009 |
| More memory than the run was given with `--max-memory` (13.1) | E3010 |

Floating point follows IEEE 754: `1.0 / 0.0` is `inf` and `0.0 / 0.0` is `NaN`. They
are not errors.

### 9.2 Integer arithmetic

`/` truncates toward zero. `%` takes the sign of the left operand, and
`\min_int() % -1` is `0`. Nothing wraps silently.

## 10. Values, mutation and display

### 10.1 Value semantics

Every value is an immutable tree that is copied cheaply. Binding a value, passing it,
returning it or storing it in a list copies it: later changes to one side are never
visible on the other. Mutable state exists only in a binding declared with `uruz`.

### 10.2 Mutation

Changing a mutable binding, a field of one, or an element of a list or map held by one
changes that binding only. Lists and maps are copied when they are changed while also
being used elsewhere, so no two places ever share a mutable value.

### 10.3 Closures and reference cycles

A closure copies the values of the variables it uses when it is created. The copies are
read-only inside the closure.

**Reference cycles cannot be built.** A value is never a pointer into another value, and
every change copies first, so a list can never come to contain itself. A program that
tries, `\xs.\push(\xs)`, stores a snapshot of the old list. No cycle collector is needed.

### 10.4 Display

`\str(\x)` and the REPL print values in this form. Identifiers and Boolean literals are
printed with runes, or in ASCII form when the REPL is in `:ascii` mode.

| Value | Display |
|---|---|
| `()` | `()` |
| `Bool` | the keyword runes `ᛏ` and `ᚾ`; `tiwaz` and `naudiz` in ASCII form |
| `Int` | decimal, `-` in front |
| `Float` | shortest text that reads back as the same float; a whole number keeps `.0`, as `1.0`; `NaN`, `inf`, `-inf` |
| `Str` | the text itself; inside a list, map, struct or variant it is quoted with the escapes of 2.8 |
| `List` | `[a, b, c]`, `[]` |
| `Map` | `{k: v, k: v}`, `{}` |
| struct | `Name(field, field)` |
| enum value | `variant`, `variant(payload)`; so `\none`, `\some(1)`, `\ok(1)`, `\err("boom")` |
| function, closure, built-in | `<function name>`, `<closure>`, `<builtin name>` |
| `Json` | compact JSON text |
| `Bytes` | `<bytes 0a1b2c>`: the bytes as lower-case hexadecimal digits; `<bytes>` when there are none |
| `Path` | the text of the path; inside a list, map, struct or variant it is quoted as a `Str` is |
| `Sealed` | `<sealed>`, whatever it holds |

The printed form of a struct, enum value, list or map is valid Erilaz that reads back to
an equal value, unless it holds a function, a byte string or a sealed value.

## 11. Standard library

Names are ordinary rune identifiers. Every name uses only escape keys, digits and `_`,
so no standard library name contains the letter `c` or `v`. The list is normative: it is
tested against the code.

The **Grant** column names the grant a function needs (section 13). `uruz` in that column
marks a function that changes its first argument: that argument must be a mutable binding
or a path into one, exactly like the target of an assignment. `json` marks a function
whose type must have a JSON form (12.4). Every function that can fail returns a `Result`
or an `Option`; none of them aborts on bad input unless the table says so.

| Name (ASCII form) | Rune form | Type | Grant | Meaning |
|---|---|---|---|---|
| `\print` | ᛈᚱᛁᚾᛏ | `(s: Str) -> Unit` | none | Writes `s` to stdout without a newline. Control characters are written as escapes (11.1). |
| `\println` | ᛈᚱᛁᚾᛏᛚᚾ | `(s: Str) -> Unit` | none | Writes `s` and a newline to stdout. Control characters are written as escapes (11.1). |
| `\eprint` | ᛖᛈᚱᛁᚾᛏ | `(s: Str) -> Unit` | none | Writes `s` to stderr without a newline. Control characters are written as escapes (11.1). |
| `\eprintln` | ᛖᛈᚱᛁᚾᛏᛚᚾ | `(s: Str) -> Unit` | none | Writes `s` and a newline to stderr. Control characters are written as escapes (11.1). |
| `\print_raw` | ᛈᚱᛁᚾᛏ_ᚱᚨᚹ | `(s: Str) -> Unit` | none | Writes `s` to stdout exactly as it is. |
| `\eprint_raw` | ᛖᛈᚱᛁᚾᛏ_ᚱᚨᚹ | `(s: Str) -> Unit` | none | Writes `s` to stderr exactly as it is. |
| `\show` | ᛊᚺᛟᚹ | `(s: Str) -> Str` | none | `s` as a string literal writes it, in quotes, with an escape for every character that cannot be seen (11.1). |
| `\read_line` | ᚱᛖᚨᛞ_ᛚᛁᚾᛖ | `() -> Result<Option<Str>, Str>` | none | Reads one line from stdin without its line ending. `\ok(\none)` is end of input. |
| `\read_all` | ᚱᛖᚨᛞ_ᚨᛚᛚ | `() -> Result<Str, Str>` | none | Reads all of stdin as UTF-8 text. |
| `\args` | ᚨᚱᚷᛊ | `() -> List<Str>` | none | Arguments given after the script path on the command line. |
| `\exit` | ᛖᚦᛁᛏ | `(code: Int) -> Never` | none | Ends the process with `code` (its low 8 bits). Never returns. |
| `\read_text` | ᚱᛖᚨᛞ_ᛏᛖᚦᛏ | `(path: Path) -> Result<Str, Str>` | read | Reads a UTF-8 text file. |
| `\write_text` | ᚹᚱᛁᛏᛖ_ᛏᛖᚦᛏ | `(path: Path, text: Str) -> Result<Unit, Str>` | write | Creates or truncates a file and writes `text`. |
| `\append_text` | ᚨᛈᛈᛖᚾᛞ_ᛏᛖᚦᛏ | `(path: Path, text: Str) -> Result<Unit, Str>` | write | Appends `text` to a file, creating it if needed. |
| `\read_bytes` | ᚱᛖᚨᛞ_ᛒᛇᛏᛖᛊ | `(path: Path) -> Result<Bytes, Str>` | read | Reads a file as bytes. |
| `\write_bytes` | ᚹᚱᛁᛏᛖ_ᛒᛇᛏᛖᛊ | `(path: Path, bytes: Bytes) -> Result<Unit, Str>` | write | Creates or truncates a file and writes `bytes`. |
| `\file_exists` | ᚠᛁᛚᛖ_ᛖᚦᛁᛊᛏᛊ | `(path: Path) -> Bool` | read | True when a file or directory exists at `path`. |
| `\list_dir` | ᛚᛁᛊᛏ_ᛞᛁᚱ | `(path: Path) -> Result<List<Str>, Str>` | read | Names of the entries of a directory, sorted. A name becomes a path with `\join_path`. |
| `\to_path` | ᛏᛟ_ᛈᚨᛏᚺ | `(text: Str) -> Result<Path, Str>` | none | The path that `text` names. Fails when `text` is empty or holds a control character (6.4). |
| `\join_path` | ᛃᛟᛁᚾ_ᛈᚨᛏᚺ | `(base: Path, name: Str) -> Result<Path, Str>` | none | The path of `name` below `base`. Fails when `name` could lead out of `base` (6.4). |
| `\setting` | ᛊᛖᛏᛏᛁᚾᚷ | `(name: Str) -> Option<Str>` | env | The value of the environment variable `name`. |
| `\sealed_setting` | ᛊᛖᚨᛚᛖᛞ_ᛊᛖᛏᛏᛁᚾᚷ | `(name: Str) -> Option<Sealed>` | env | The value of the environment variable `name`, sealed. It is at no time a `Str` of the program. |
| `\seal` | ᛊᛖᚨᛚ | `(s: Str) -> Sealed, (b: Bytes) -> Sealed` | none | Seals bytes, or the UTF-8 bytes of a text (6.4). |
| `\unseal` | ᚢᚾᛊᛖᚨᛚ | `(s: Sealed) -> Bytes` | none | The bytes a sealed value holds: the one way out of it. |
| `\same` | ᛊᚨᛗᛖ | `(a: Sealed, b: Sealed) -> Bool, (a: Bytes, b: Bytes) -> Bool` | none | True when both hold the same bytes. It reads every byte of both and does not stop at the first difference. |
| `\length` | ᛚᛖᚾᚷᛏᚺ | `(Str) -> Int, (Bytes) -> Int, (List<a>) -> Int, (Map<a, b>) -> Int` | none | Number of code points in a string, of bytes in a byte string, or of entries in a list or map. |
| `\str` | ᛊᛏᚱ | `(x: a) -> Str` | none | The display form of a value (see 10.4). |
| `\to_upper` | ᛏᛟ_ᚢᛈᛈᛖᚱ | `(s: Str) -> Str` | none | Upper-case copy of `s`. |
| `\to_lower` | ᛏᛟ_ᛚᛟᚹᛖᚱ | `(s: Str) -> Str` | none | Lower-case copy of `s`. |
| `\trim` | ᛏᚱᛁᛗ | `(s: Str) -> Str` | none | Copy of `s` without leading or trailing white space. |
| `\split` | ᛊᛈᛚᛁᛏ | `(s: Str, sep: Str) -> List<Str>` | none | Splits `s` on every occurrence of `sep`. `sep` must not be empty. |
| `\join` | ᛃᛟᛁᚾ | `(parts: List<Str>, sep: Str) -> Str` | none | Joins `parts` with `sep` between them. |
| `\has` | ᚺᚨᛊ | `(s: Str, sub: Str) -> Bool, (xs: List<a>, x: a) -> Bool, (m: Map<a, b>, k: a) -> Bool` | none | Substring test, element test, or key test. |
| `\starts_with` | ᛊᛏᚨᚱᛏᛊ_ᚹᛁᛏᚺ | `(s: Str, prefix: Str) -> Bool` | none | True when `s` begins with `prefix`. |
| `\ends_with` | ᛖᚾᛞᛊ_ᚹᛁᛏᚺ | `(s: Str, suffix: Str) -> Bool` | none | True when `s` ends with `suffix`. |
| `\rewrite` | ᚱᛖᚹᚱᛁᛏᛖ | `(s: Str, from: Str, to: Str) -> Str` | none | Copy of `s` with every occurrence of `from` replaced by `to`. `from` must not be empty. |
| `\find` | ᚠᛁᚾᛞ | `(s: Str, sub: Str) -> Option<Int>` | none | Code point index of the first occurrence of `sub`, or `\none`. |
| `\substring` | ᛊᚢᛒᛊᛏᚱᛁᚾᚷ | `(s: Str, start: Int, end: Int) -> Result<Str, Str>` | none | Code points from `start` to `end`. Fails when the range is not inside `s` or does not fall on code point boundaries. |
| `\glyphs` | ᚷᛚᛇᛈᚺᛊ | `(s: Str) -> List<Str>` | none | The code points of `s`, each as a one-code-point string. |
| `\ord` | ᛟᚱᛞ | `(s: Str) -> Result<Int, Str>` | none | The code point number of a one-code-point string. |
| `\glyph` | ᚷᛚᛇᛈᚺ | `(n: Int) -> Result<Str, Str>` | none | The string of one code point with number `n`. Rejects surrogates and values above U+10FFFF. |
| `\parse_int` | ᛈᚨᚱᛊᛖ_ᛁᚾᛏ | `(s: Str) -> Option<Int>` | none | Parses a decimal integer, with optional leading `-`. |
| `\byte_length` | ᛒᛇᛏᛖ_ᛚᛖᚾᚷᛏᚺ | `(s: Str) -> Int` | none | Number of UTF-8 bytes of `s`. |
| `\to_bytes` | ᛏᛟ_ᛒᛇᛏᛖᛊ | `(s: Str) -> Bytes` | none | The UTF-8 bytes of `s`. |
| `\to_text` | ᛏᛟ_ᛏᛖᚦᛏ | `(b: Bytes) -> Result<Str, Str>` | none | The text that `b` is in UTF-8. Fails when `b` is not valid UTF-8. |
| `\from_list` | ᚠᚱᛟᛗ_ᛚᛁᛊᛏ | `(xs: List<Int>) -> Result<Bytes, Str>` | none | The byte string of the bytes in `xs`. Fails when an element is not from 0 to 255. |
| `\to_list` | ᛏᛟ_ᛚᛁᛊᛏ | `(b: Bytes) -> List<Int>` | none | The bytes of `b`, each an `Int` from 0 to 255. |
| `\hex` | ᚺᛖᚦ | `(b: Bytes) -> Str` | none | Two lower-case hexadecimal digits for each byte. |
| `\parse_hex` | ᛈᚨᚱᛊᛖ_ᚺᛖᚦ | `(s: Str) -> Result<Bytes, Str>` | none | The bytes that hexadecimal digits name, in either case. Fails on an odd number of digits and on any other character. |
| `\base64` | ᛒᚨᛊᛖ64 | `(b: Bytes) -> Str` | none | Base64 with the alphabet of RFC 4648 section 4, padded with `=`. |
| `\parse_base64` | ᛈᚨᚱᛊᛖ_ᛒᚨᛊᛖ64 | `(s: Str) -> Result<Bytes, Str>` | none | The bytes of such text. Strict: the padding must be there, and no white space, no other character and no unused bit that is set is accepted. |
| `\base64_url` | ᛒᚨᛊᛖ64_ᚢᚱᛚ | `(b: Bytes) -> Str` | none | Base64 with the URL-safe alphabet of RFC 4648 section 5, without padding. |
| `\parse_base64_url` | ᛈᚨᚱᛊᛖ_ᛒᚨᛊᛖ64_ᚢᚱᛚ | `(s: Str) -> Result<Bytes, Str>` | none | The bytes of such text. Strict in the same way, and padding is not accepted. |
| `\sha256` | ᛊᚺᚨ256 | `(b: Bytes) -> Bytes` | none | The SHA-256 digest of `b` (FIPS 180-4): 32 bytes. |
| `\keyed_sha256` | ᚲᛖᛇᛖᛞ_ᛊᚺᚨ256 | `(key: Sealed, data: Bytes) -> Bytes` | none | The keyed digest HMAC-SHA-256 of `data` under `key` (RFC 2104): 32 bytes. |
| `\bit_and` | ᛒᛁᛏ_ᚨᚾᛞ | `(a: Int, b: Int) -> Int` | none | The bits set in both (11.2). |
| `\bit_or` | ᛒᛁᛏ_ᛟᚱ | `(a: Int, b: Int) -> Int` | none | The bits set in either. |
| `\bit_xor` | ᛒᛁᛏ_ᚦᛟᚱ | `(a: Int, b: Int) -> Int` | none | The bits set in exactly one. |
| `\bit_not` | ᛒᛁᛏ_ᚾᛟᛏ | `(a: Int) -> Int` | none | Every bit turned. |
| `\shift_left` | ᛊᚺᛁᚠᛏ_ᛚᛖᚠᛏ | `(a: Int, n: Int) -> Int` | none | The bits of `a` moved `n` places up. The bits moved out are lost. `n` is from 0 to 63. |
| `\shift_right` | ᛊᚺᛁᚠᛏ_ᚱᛁᚷᚺᛏ | `(a: Int, n: Int) -> Int` | none | The bits of `a` moved `n` places down, with zeros moved in. `n` is from 0 to 63. |
| `\parse_float` | ᛈᚨᚱᛊᛖ_ᚠᛚᛟᚨᛏ | `(s: Str) -> Option<Float>` | none | Parses a float, with optional leading `-`. |
| `\push` | ᛈᚢᛊᚺ | `(xs: List<a>, x: a) -> Unit` | `uruz` | Appends `x` to `xs`. |
| `\pop` | ᛈᛟᛈ | `(xs: List<a>) -> Option<a>` | `uruz` | Removes and returns the last element. |
| `\insert` | ᛁᚾᛊᛖᚱᛏ | `(xs: List<a>, i: Int, x: a) -> Unit` | `uruz` | Inserts `x` at index `i`. `i` must be from 0 to the length. |
| `\take` | ᛏᚨᚲᛖ | `(xs: List<a>, i: Int) -> a, (m: Map<a, b>, k: a) -> Option<b>` | `uruz` | Removes and returns the element at `i`, or the value of a key (`\none` when absent). |
| `\wipe` | ᚹᛁᛈᛖ | `(xs: List<a>) -> Unit` | `uruz` | Removes every element of `xs`. |
| `\get` | ᚷᛖᛏ | `(xs: List<a>, i: Int) -> Option<a>, (b: Bytes, i: Int) -> Option<Int>, (m: Map<a, b>, k: a) -> Option<b>` | none | Element or byte at `i`, or value of a key, or `\none`. |
| `\append` | ᚨᛈᛈᛖᚾᛞ | `(xs: List<a>, ys: List<a>) -> List<a>` | none | A new list with the elements of `ys` after those of `xs`. |
| `\flip` | ᚠᛚᛁᛈ | `(xs: List<a>) -> List<a>` | none | A new list with the elements in reverse order. |
| `\sort` | ᛊᛟᚱᛏ | `(xs: List<a>) -> List<a>` | none | A sorted copy of a list of `Int`, `Float` or `Str`. |
| `\sort_by` | ᛊᛟᚱᛏ_ᛒᛇ | `(xs: List<a>, cmp: (a, a) -> Int) -> List<a>` | none | A stable sorted copy. `cmp` returns negative, zero or positive. |
| `\range` | ᚱᚨᚾᚷᛖ | `(end: Int) -> List<Int>, (start: Int, end: Int) -> List<Int>` | none | `start` to `end - 1`, or `0` to `end - 1`. |
| `\first` | ᚠᛁᚱᛊᛏ | `(xs: List<a>) -> Option<a>` | none | First element, or `\none`. |
| `\last` | ᛚᚨᛊᛏ | `(xs: List<a>) -> Option<a>` | none | Last element, or `\none`. |
| `\rest` | ᚱᛖᛊᛏ | `(xs: List<a>) -> List<a>` | none | A copy without the first element. |
| `\segment` | ᛊᛖᚷᛗᛖᚾᛏ | `(xs: List<a>, start: Int, end: Int) -> Result<List<a>, Str>, (b: Bytes, start: Int, end: Int) -> Result<Bytes, Str>` | none | Elements or bytes from `start` to `end - 1`. Fails when the range is not inside the list or the byte string. |
| `\sum` | ᛊᚢᛗ | `(xs: List<Int>) -> Int` | none | Sum of the elements. Overflow is a runtime error. |
| `\map` | ᛗᚨᛈ | `(xs: List<a>, f: (a) -> b) -> List<b>` | none | `f` applied to every element. |
| `\filter` | ᚠᛁᛚᛏᛖᚱ | `(xs: List<a>, f: (a) -> Bool) -> List<a>` | none | The elements for which `f` returns true. |
| `\fold` | ᚠᛟᛚᛞ | `(xs: List<a>, init: b, f: (b, a) -> b) -> b` | none | Left fold: `f` over the elements starting from `init`. |
| `\set` | ᛊᛖᛏ | `(m: Map<a, b>, k: a, v: b) -> Unit` | `uruz` | Inserts or overwrites the value of key `k`. |
| `\keys` | ᚲᛖᛇᛊ | `(m: Map<a, b>) -> List<a>` | none | The keys in insertion order. |
| `\items` | ᛁᛏᛖᛗᛊ | `(m: Map<a, b>) -> List<b>` | none | The values in insertion order. |
| `\is_some` | ᛁᛊ_ᛊᛟᛗᛖ | `(o: Option<a>) -> Bool` | none | True for `\some`. |
| `\is_none` | ᛁᛊ_ᚾᛟᚾᛖ | `(o: Option<a>) -> Bool` | none | True for `\none`. |
| `\unwrap_or` | ᚢᚾᚹᚱᚨᛈ_ᛟᚱ | `(x: Option<a> | Result<a, b>, default: a) -> a` | none | The value inside `\some` or `\ok`, otherwise `default`. |
| `\unwrap` | ᚢᚾᚹᚱᚨᛈ | `(x: Option<a> | Result<a, b>) -> a` | none | The value inside `\some` or `\ok`. Aborts the program otherwise. |
| `\must` | ᛗᚢᛊᛏ | `(x: Option<a> | Result<a, b>, msg: Str) -> a` | none | Like `\unwrap`, but the abort reports `msg`. |
| `\ok_inner` | ᛟᚲ_ᛁᚾᚾᛖᚱ | `(r: Result<a, b>) -> Option<a>` | none | The value inside `\ok`, otherwise `\none`. |
| `\err_inner` | ᛖᚱᚱ_ᛁᚾᚾᛖᚱ | `(r: Result<a, b>) -> Option<b>` | none | The value inside `\err`, otherwise `\none`. |
| `\is_ok` | ᛁᛊ_ᛟᚲ | `(r: Result<a, b>) -> Bool` | none | True for `\ok`. |
| `\is_err` | ᛁᛊ_ᛖᚱᚱ | `(r: Result<a, b>) -> Bool` | none | True for `\err`. |
| `\json_parse` | ᛃᛊᛟᚾ_ᛈᚨᚱᛊᛖ | `(text: Str) -> Result<Json, Str>` | none | Parses JSON text (see section 12). |
| `\json_str` | ᛃᛊᛟᚾ_ᛊᛏᚱ | `(j: Json) -> Str` | none | Compact JSON text. |
| `\json_pretty` | ᛃᛊᛟᚾ_ᛈᚱᛖᛏᛏᛇ | `(j: Json) -> Str` | none | JSON text indented by two spaces. |
| `\json_get` | ᛃᛊᛟᚾ_ᚷᛖᛏ | `(j: Json, key: Str) -> Option<Json>` | none | The member of a JSON object, or `\none`. |
| `\json_at` | ᛃᛊᛟᚾ_ᚨᛏ | `(j: Json, i: Int) -> Option<Json>` | none | The element of a JSON array, or `\none`. |
| `\json_kind` | ᛃᛊᛟᚾ_ᚲᛁᚾᛞ | `(j: Json) -> Str` | none | One of `null`, `bool`, `int`, `float`, `str`, `list`, `map`. |
| `\dekode` | ᛞᛖᚲᛟᛞᛖ | `(j: Json) -> Result<a, Str>` | json | Decodes JSON into a value of type `a`, which the context must determine (see 12.4). |
| `\to_json` | ᛏᛟ_ᛃᛊᛟᚾ | `(x: a) -> Json` | json | Encodes a value as JSON. `a` must have a JSON form (see 12.4). |
| `\abs` | ᚨᛒᛊ | `(x: Int | Float) -> Int | Float` | none | Absolute value. `\abs(\min_int())` is a runtime error. |
| `\min` | ᛗᛁᚾ | `(a: Int, b: Int) -> Int, (a: Float, b: Float) -> Float` | none | The smaller argument. |
| `\max` | ᛗᚨᚦ | `(a: Int, b: Int) -> Int, (a: Float, b: Float) -> Float` | none | The larger argument. |
| `\sqrt` | ᛊᛜᚱᛏ | `(x: Float) -> Float` | none | Square root, by IEEE 754 (negative input gives NaN). |
| `\floor` | ᚠᛚᛟᛟᚱ | `(x: Float) -> Float` | none | Largest integral value not above `x`. |
| `\round_up` | ᚱᛟᚢᚾᛞ_ᚢᛈ | `(x: Float) -> Float` | none | Smallest integral value not below `x`. |
| `\round` | ᚱᛟᚢᚾᛞ | `(x: Float) -> Float` | none | Nearest integral value, halfway away from zero. |
| `\to_int` | ᛏᛟ_ᛁᚾᛏ | `(f: Float) -> Int` | none | Truncates toward zero. NaN, infinity and out-of-range values are runtime errors. |
| `\to_float` | ᛏᛟ_ᚠᛚᛟᚨᛏ | `(i: Int) -> Float` | none | Converts, rounding to the nearest `Float`. |
| `\min_int` | ᛗᛁᚾ_ᛁᚾᛏ | `() -> Int` | none | The smallest `Int`. |
| `\max_int` | ᛗᚨᚦ_ᛁᚾᛏ | `() -> Int` | none | The largest `Int`. |
| `\type_name` | ᛏᛇᛈᛖ_ᚾᚨᛗᛖ | `(x: a) -> Str` | none | The name of the static type of `x`. |

Names in this table are given in ASCII form; the rune column is the same identifier.

### 11.1 Output that does not drive the terminal

A script prints what it read, and what it read may be hostile. So `\print`, `\println`,
`\eprint` and `\eprintln` write every control character of their text (U+0000 to
U+001F, U+007F to U+009F) as an escape. The line feed and the tab are the two
exceptions: they are written as themselves. The escapes are those of a string literal
(2.8): `\r`, `\0`, and `\u{hex}` for the rest, so the escape character is written as
the six characters `\u{1b}`. Nothing else is changed. A backslash of the text is written
as it is, and so is every character that is not a control character.

A line of input therefore cannot clear the screen, move the cursor, set the title of the
window, or write over what was printed before it.

`\print_raw` and `\eprint_raw` write a text exactly as it is. They are for output that
is meant to hold control characters, such as colors the script itself chose.

`\show(\s)` gives `\s` as a string literal writes it: in double quotes, with `\\`,
`\"`, `\n`, `\t`, `\r` and `\0`, and `\u{hex}` for every other character of the
table of 2.10. It is what a script prints when its reader must be able to tell what a
text holds, as in `\println(\show(\name))`: a zero-width space, a bidirectional
control and a tag character are all seen. The result, read as a string literal, is the
same text.

The REPL prints a value by the rule of `\println`, and a runtime diagnostic that quotes
a text of the program by the rule of `\show`.

### 11.2 Bits and digests

The six bit functions read an `Int` as its 64 bits in two's complement. None of them
can overflow. `\shift_right` moves zeros in, so `\shift_right(-1, 60)` is 15. A shift
by less than 0 or by more than 63 places is E3007.

`\sha256` and `\keyed_sha256` are written in this repository and tested against the
vectors that their standards publish. They are the only two: v0 has no cipher, no
signature and no random numbers, since each of those is easy to write wrongly in a way
that no test shows.

## 12. JSON

### 12.1 The `Json` type

A `Json` value is one of: `null`, a Boolean, an integer, a float, a string, an array,
or an object. `Json` is a dead end for the type system: nothing can be taken out of it
without either checking its kind, with `\json_kind`, `\json_get` and `\json_at`, or decoding
it into a typed value with `\dekode`. There is no cast and no `any`.

### 12.2 Parsing

`\json_parse` accepts exactly the JSON of RFC 8259. It rejects, each with a message that
gives the position:

* anything not valid UTF-8, a byte order mark, or text after the value;
* single quotes, trailing commas, comments, `NaN`, `Infinity` and numbers with a leading
  zero such as `01`;
* control characters inside strings that are not escaped, and `\u` escapes that name a
  surrogate;
* a duplicate key in one object.

Each of these is reported through the returned `\err` text. Limits:

| Limit | Default |
|---|---|
| `json_max_depth` | 128 |
| `json_max_bytes` | 16 MiB of input |
| `json_max_nodes` | 1,000,000 values |

**Numbers.** The parser rejects what it cannot represent exactly:

* An integer must fit in a signed 64-bit integer.
* A number with a fraction or exponent is stored as a `Float`, correctly rounded. It is
  rejected when it has more than 17 significant digits (trailing zeros do not count),
  because no 64-bit float can carry them, and when it would overflow to infinity or
  underflow to zero.

A decimal such as `0.1` has no exact binary form. Erilaz stores the correctly rounded
`Float` and does not pretend otherwise: `Float` is binary.

### 12.3 Text

`\json_str` prints compact text with no spaces: `{"a":1,"b":[1,2]}`. `\json_pretty` indents
by two spaces. Object keys keep their order. Strings are escaped as JSON requires.
A float that is NaN or infinite cannot be printed as JSON and is E3007.

### 12.4 Decoding and encoding

`\dekode(\j)` returns `Result<T, Str>` where `T` is decided by the context: an annotated
binding, an ascription, the parameter of a call, or a declared return type. If no context
fixes `T` it is E2006. `\to_json(\x)` is the inverse.

| Type | JSON form |
|---|---|
| `Int`, `Bool`, `Str` | the same kind only |
| `Float` | a float, or an integer up to 2^53 |
| `()` | `null` |
| `List<T>` | an array |
| `Map<Str, V>` | an object; any other key type has no JSON form |
| `Option<T>` | `null`, or the form of `T` |
| struct | an object with exactly the declared fields; a field of type `Option<T>` may be absent |
| enum | an object with one key, the variant name, whose value is `null` or an array of payloads |
| `Json` | itself |

`Result`, `Bytes`, `Path`, `Sealed` and function types have no JSON form: `\to_json` or
`\dekode` at such a type, or at a type that holds one, is E2014. Decoding is strict: a missing field, an unknown field, or a value of the wrong
kind is an `\err` that names the field. The name of a field or a variant in JSON is its
ASCII form without the backslash: the field `\name` is the key `"name"`. Decoding stops with an error at depth
`max_decode_depth`.

## 13. Privilege model

**Deny by default.** A script can write to stdout and stderr and read stdin. Nothing
else, unless `erilaz` is started with a grant:

| Grant | Allows |
|---|---|
| `--allow-read=<path>` | reading the file, or any file under the directory |
| `--allow-write=<path>` | writing the file, or any file under the directory |
| `--allow-env=<NAME>` | `\setting` and `\sealed_setting` of that one variable |

The REPL takes the same flags and has the same default of no grant. There is no network,
no process spawning and no FFI in v0, granted or not.

* All file and environment access of a running program goes through one module, which
  checks the grants. No other part of the implementation reads or writes a file.
* A path is canonicalized before the check: symbolic links are followed and `..` is
  resolved. The canonical path must be the granted path or lie under a granted
  directory. So `..` traversal and symlinks that leave a granted directory are denied.
* A grant for a path that does not exist yet is taken to be its nearest existing parent
  plus the remaining name, so a script may create a file it is granted to write.
* **A privilege violation is fatal.** It is not an I/O failure the script can handle: it
  ends the program with E4001 and exit code 4. An ordinary failure such as a missing
  file is a `Result` and carries no path information beyond what the script already had.
* `\setting` or `\sealed_setting` of an ungranted variable is a violation, not
  `\none`, so a script cannot probe the environment.
* **Known limitation: time of check to time of use.** The check and the open are two
  steps. A symbolic link inside a granted directory that is replaced between them can
  redirect the open. Erilaz does not defend a script from an attacker who can write into
  a granted directory while the script runs.

### 13.1 Budgets

`erilaz run` and `erilaz repl` take two more flags. Neither has a default: without the
flag the run has no budget.

| Flag | Bounds | When it is spent |
|---|---|---|
| `--max-steps=<n>` | the steps of the run | E3009 |
| `--max-memory=<bytes>` | the bytes that live values hold | E3010 |

* A step is one evaluation of an expression. A call of a built-in function is one step
  whatever it does: the limits of section 14 bound what one such call can cost.
* The memory counted is the content of the live strings, byte strings, lists and maps. A
  string or a byte string counts its bytes, a list 16 bytes for each element and a map
  48 for each entry. What a list or a map holds counts for itself, and a value held in
  several places counts once. This is not the memory of the process, which is larger: it
  is a number that grows with what the script keeps, and is the same on every machine.
* A budget that is spent is a runtime error with exit code 3. It cannot be caught.
* `<n>` and `<bytes>` are decimal numbers from 1 up. Anything else is a wrong command
  line, with exit code 1.
* In the REPL every entry has the steps anew, and the memory is that of the session.

A loop that hostile input drives ends when the input lets it. A budget ends it sooner.

### 13.2 The grants a script can use

`erilaz check --grants <file.erz>` checks the file, runs nothing, and lists every place
where the script names a built-in function that needs a grant: one line for each, with
the grant, the position, the function, and the path or the name of the variable when
that argument is a literal.

```
read   report.erz:4:15   \read_text        "data/in.json"
env    report.erz:6:16   \sealed_setting   "REPORT_KEY"
write  report.erz:21:5   \write_text       not a literal
```

`not a literal` says that the path or the name is worked out while the script runs, so
only the grants given at launch decide what that call may touch. A function that is
named and never called is listed too, with `not called here` in the last column.

The list leaves nothing out: Erilaz has no way to call a function by a name made at run
time and no way to run text as code, so a script reaches a file or the environment only
where it names one of these functions. A reader can decide what to grant from the list.

The exit code is 0, or 2 when the file has a diagnostic.

## 14. Limits (normative)

Every limit is an explicit Erilaz limit. Reaching one is a diagnostic, never a crash.

| Limit | Default | Enforced by | Error |
|---|---|---|---|
| `max_source_bytes` | 67,108,864 | lexer | E0014 |
| `max_nesting_depth` | 256 | parser: one level for every expression, pattern and type it descends into, and for every link of a chain of operators, calls, indexes or fields. Brackets and blocks count nothing by themselves | E1002 |
| `max_type_depth` | 128 | checker: type arguments and struct fields | E2012 |
| `max_type_parts` | 10,000 | checker: the parts of one type, counted as often as they stand in it | E2012 |
| `max_match_work` | 1,000,000 | checker: exhaustiveness proof | E2016 |
| `max_call_depth` | 1,000 | interpreter: nested calls | E3005 |
| `max_eval_depth` | 10,000 | interpreter: nested evaluations, calls included | E3005 |
| `max_string_bytes` | 67,108,864 | interpreter: strings, byte strings and rendered text | E3006 |
| `max_list_len` | 4,000,000 | interpreter | E3006 |
| `max_map_len` | 1,000,000 | interpreter | E3006 |
| `max_decode_depth` | 256 | interpreter: `\dekode`; the depth of what `\to_json` makes | `\err`; E3006 |
| `json_max_depth` | 128 | JSON parser | `\err` |
| `json_max_bytes` | 16,777,216 | JSON parser | `\err` |
| `json_max_nodes` | 1,000,000 | JSON parser; the values `\to_json` makes | `\err`; E3006 |
| `host_stack_bytes` | 67,108,864 | driver: stack of the thread that runs the pipeline | none |
| `fmt_max_width` | 100 | formatter | none |
| `fmt_indent` | 4 | formatter | none |

The pipeline runs on a thread with `host_stack_bytes` of stack. The Erilaz limits are
sized so that this stack is never exhausted first: at the limits the pipeline uses well
under a quarter of it, measured in a debug build, the configuration with the largest
stack frames. The entry points that take source start that thread themselves
(`erilaz_core::host::with_host_stack`), so that no caller needs to know it; the functions
that take tokens or a tree say that they need it. If the operating system refuses a thread
that large, one with half and then with a quarter of that stack is tried, and a quarter is
what the limit is tested against. A thread that still cannot be started is E6001.

What the parser makes of `max_nesting_depth`: the statement `((((1))))` with 255 pairs
of parentheses parses and the 256th is E1002, the same for 255 nested lists, 255 unary
operators, a chain of 255 operators, calls, indexes or fields, 255 `isaz` nested in each
other's blocks or through `ehwaz`, 255 nested closures or `mannaz`, 255 nested type
arguments, and 254 nested constructor patterns. Everything that is flat, such as a list
of 20,000 elements or a block of 20,000 statements, is not limited by it.

Measured so far, in a debug build: the parser at that limit, for each of those thirteen
ways of recursing, fits in 6 MiB of stack and overflows 5 MiB.
The interpreter at `max_eval_depth` and at `max_call_depth`, through nested operators,
blocks, matches, closures and the built-ins that call back, fits in 6 MiB as well; its
crate is built with `opt-level = 1` in a debug build for that. A test runs it on a quarter
of `host_stack_bytes`.

## 15. Diagnostics and exit codes

### 15.1 Format

```
error[E2003]: mismatched types: expected `Int`, found `Str`
  ┌─ fib.erz:3:12
  │
3 │ laukaz \n: \int = "seven";
  │            ^^^^   ^^^^^^^
  │            |       |
  │            |       this has type `Str`
  │            expected `Int` because of this annotation
```

A diagnostic has a code, a message, and one or more labelled positions. Source lines are
echoed with control and format characters escaped (2.10). Identifiers in a message are
shown in both forms when they are not ASCII: `ᚠᛁᛒ` (`\fib`). Paths are printed as they
were given on the command line.

### 15.2 Codes (normative)

| Code | Stage | Meaning |
|---|---|---|
| E0001 | lex | invalid UTF-8 |
| E0002 | lex | bidirectional control character in source |
| E0003 | lex | unexpected character |
| E0004 | lex | invalid identifier or alias |
| E0005 | lex | invalid rune escape |
| E0006 | lex | a Runic codepoint that is not one of the 24 |
| E0007 | lex | reserved word |
| E0008 | lex | a keyword rune used as a one-rune identifier |
| E0009 | lex | malformed numeric literal |
| E0010 | lex | integer literal out of range |
| E0011 | lex | float literal out of range |
| E0012 | lex | malformed string literal |
| E0013 | lex | unterminated block comment |
| E0014 | lex | source file too large |
| E0015 | lex | a character in source that cannot be seen |
| E1001 | parse | unexpected token |
| E1002 | parse | nesting too deep |
| E1004 | parse | invalid assignment target |
| E1005 | parse | declaration outside the top level |
| E2001 | check | unknown identifier |
| E2002 | check | name declared twice |
| E2003 | check | mismatched types |
| E2004 | check | unknown type |
| E2005 | check | wrong number of type arguments |
| E2006 | check | cannot infer a type |
| E2007 | check | wrong number of arguments |
| E2008 | check | non-exhaustive match |
| E2009 | check | unreachable pattern |
| E2010 | check | cannot assign to this place |
| E2011 | check | `gebo`, `berkanan` or `kauna` outside its construct |
| E2012 | check | recursive or too deeply nested type |
| E2013 | check | type cannot be compared |
| E2014 | check | type has no JSON form |
| E2015 | check | invalid map key type |
| E2016 | check | match too complex to check |
| E2017 | check | a string literal that is not a path |
| E3001 | run | arithmetic overflow |
| E3002 | run | division by zero |
| E3003 | run | index out of range or key absent |
| E3004 | run | `\unwrap` or `\must` failed |
| E3005 | run | stack too deep |
| E3006 | run | resource limit exceeded |
| E3007 | run | invalid argument |
| E3008 | run | output could not be written |
| E3009 | run | step budget spent |
| E3010 | run | memory budget spent |
| E4001 | run | privilege denied |
| E6001 | internal | internal error: a bug in erilaz, never a fault of the program |

### 15.3 Exit codes

| Code | Meaning |
|---|---|
| 0 | success |
| 1 | wrong command line, or an input file that could not be read |
| 2 | the program has a lex, parse or type diagnostic; it did not run |
| 3 | runtime error |
| 4 | privilege denied |
| 5 | `fmt --check` found a file that is not formatted |
| 6 | internal error |
| `n` | `\exit(n)`, the low 8 bits of `n` |

When stdout closes early, as with `| head`, the program stops quietly with code 0.

## 16. Formatter

`erilaz fmt [--check] [--ascii] <paths>` formats `.erz` files. A path may be a file or a
directory; `target` and `.git` are skipped. Files are rewritten only when they change.
`--check` writes nothing and exits 5 when a file would change.

* **Canonical form is runes.** `erilaz fmt` rewrites keyword aliases to runes and `\(key)`
  escapes to runes. `erilaz fmt --ascii` writes the ASCII form: aliases and escapes.
* The formatter never changes which identifier a name refers to. It never alters the
  bytes inside a string or a comment. It never changes the radix or the digits of a
  literal, so `0y` literals keep their runes in ASCII output.
* **Parentheses.** A pair is written exactly when the expression inside it needs it where
  it stands: a looser operator under a tighter one (`(1 + 2) * 3`, `\a - (\b - \c)`),
  an expression that is called, indexed or read a field of (`(\a + \b).\f`), a map
  literal or a block where a statement could start, and a block form as the body of a
  closure. Every other pair is dropped: `(1) + 2` is written `1 + 2`.
* **Width.** A line is measured in its rune form, in both modes, so that `fmt --ascii`
  followed by `fmt` returns the canonical file exactly. No line is longer than 100
  columns, and the formatter takes every line break it can before it lets one run past.
  Four things may make a line longer, and nothing else may:
  * a comment that ends the line, or after which nothing follows but closing brackets,
    commas and `;`: a comment can be neither moved nor broken, and a closer never stands
    below one alone;
  * a token that would not fit on a line even at the indentation of the line: lines are
    broken between tokens, never inside one;
  * the lines a string or a comment runs over: what is written there is the source;
  * the operator at the end of a line of a chain, which takes its operand to the next
    line: it may stand past the width by its own width and one space.
* **What is broken.** Four spaces of indent, braces on the line of what they belong to.
  An argument list, a parameter list, a list or a map is written on one line when it
  fits, and one item to a line otherwise, with a comma after the last item that is
  dropped again when it fits; the arms of a `mannaz` end with a comma only when the
  source has one. The fields of a struct and the variants of an enum are written one to a
  line. A block is broken, unless it is empty. The operators of a chain stand at the end
  of their line and the operands start the next ones, unless a comment that ends the line
  comes between an operand and its operator. A chain is broken when a line its operators
  stand on is too long: its first line, or the line on which an operand ends that brings
  line breaks of its own, as a block does, or a list that cannot stand on one line. The
  lines such an operand fills by itself do not break the chain. The value of a binding,
  an assignment, an arm or an entry of a map stands after its `=`, `=>` or `:` when the
  line fits, and on the line below, indented, when it does not. At most one blank line is
  kept.
* **Comments.** A comment keeps its bytes and, as far as the width allows, its place. A
  comment that ends its line keeps doing so. One in the middle of a line stays there
  while what follows it fits after it; when it does not, what follows goes to the line
  below, and when the comment itself does not fit on the line, the comment goes to the
  line below with what follows it. A comment before the `)` of a dropped pair is written
  where the expression the pair wraps ends. No two statements share a line: a comment
  that trails the line of a statement and does not end it is followed by a line break.
  A file ends with exactly one line break, and no line ends with a space.
* A `;` after a block-form expression (`isaz`, `mannaz`, `raido`) is kept or omitted as
  written, and the last expression of a REPL entry gets none.
* A file that does not parse is reported with its diagnostic and is not touched.
* **Properties, tested on 2,000 generated programs, each in runes and in ASCII, and on
  206 fixed programs, the examples of sections 4 and 6 to 8 among them:** formatting is
  idempotent in either mode; `fmt --ascii` then `fmt`
  returns the canonical file, and `fmt` then `fmt --ascii` the ASCII form; both spellings
  of one program format to the same text; string and comment bytes are unchanged, and so
  are the tokens, parentheses and commas aside; the output parses to the same syntax tree
  as the input; the canonical file is spelled in runes only and the ASCII form in ASCII
  only; and every line keeps the width promise above.

## 17. REPL

`erilaz repl [--allow-read=<path>] [--allow-write=<path>] [--allow-env=<NAME>] [--max-steps=<n>] [--max-memory=<bytes>]`

* Input runs through the same pipeline as a script: lex, parse, check, interpret.
* **Multi-line input.** A form that is not complete at the end of a line continues on
  the next. The prompt changes until the form is complete. Incomplete means that the
  input ended inside the form: an unclosed block comment, a block without its `}`, a
  statement without its `;`. An unterminated string or `\` escape is an error at once,
  since neither can continue on the next line.
* **Persistent bindings.** Top-level bindings, functions and types stay for the session.
  A trailing expression has its value and type printed. A `laukaz` statement prints the name, type
  and value.
* **Rune echo.** Input that uses ASCII aliases or escapes is echoed once in runes, in
  canonical layout, before it runs.
* Commands start with `:`:

| Command | Effect |
|---|---|
| `:help` | list the commands |
| `:quit` or `:q` | leave the REPL |
| `:type e` | print the type of `e` without running it |
| `:bindings` | list the top-level bindings with their types |
| `:grants` | list the active grants |
| `:ascii` | switch the echo and value display between runes and ASCII |

## 18. Examples

`examples/` holds at least eight programs. Each has a rune form `NN_name.erz`, an ASCII
twin `NN_name.ascii.erz`, and the expected standard output in `NN_name.out`. A program
that is expected to fail also has `NN_name.err` with the expected standard error and
`NN_name.status` with its exit code. `examples/MANIFEST` lists the command line of each
program that needs one, one per line: the file name, then its flags and its arguments.
What begins with `--` is a flag of `erilaz` and stands before the file.

## 19. What v0 does not do

Bytecode or a virtual machine, user-defined generics, a module or package system beyond
single files, an LSP, concurrency, networking, FFI, performance work, and publishing.
The threat model and the reason each of these is out are stated in `README.md`.

Of what a language built for security might have, v0 leaves out: every cipher and every
signature, and random numbers; capabilities passed as values; a type that marks all
input as untrusted; and a sandbox of the operating system around the interpreter. The
brief gives the reason for each in its section 10.
