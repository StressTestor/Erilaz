<p align="center">
  <a href="docs/assets/demo.mp4"><img src="docs/assets/demo.gif" width="900" alt="The name Erilaz is carved into a dark stone in runes, and golden lichen grows into the grooves. A Fibonacci function is typed in ASCII, turns into runes, and runs. A program with a type error does not start. A program that reads /etc/passwd without a grant is stopped."></a>
</p>

<h1 align="center">ᛖᚱᛁᛚᚨᛉ</h1>

<p align="center">
  <b>Erilaz is a statically typed programming language written in Norse runes.</b><br>
  You can type it on a normal keyboard. It has no null, no exceptions, and no access to your files until you grant it.
</p>

<p align="center">
  <img alt="version 0.1.0" src="https://img.shields.io/badge/version-0.1.0-948810">
  <img alt="Rust 1.97" src="https://img.shields.io/badge/rust-1.97-948810">
  <img alt="0 dependencies" src="https://img.shields.io/badge/dependencies-0-948810">
  <img alt="unsafe forbidden" src="https://img.shields.io/badge/unsafe-forbidden-948810">
</p>

An *erilaz* is what some rune carvers called themselves. "ek erilaz", they cut into stone and bone: I, the rune master. The language takes the name, the 24 runes of the Elder Futhark, and the idea that a thing you carve should be right before you start cutting.

```erz
# Which numbers up to 30 are prime?
ᚠ ᛁᛊ_ᛈᚱᛁᛗᛖ(ᚾᚾ: ᛁᚾᛏ) -> ᛒᛟᛟᛚ {
    ᚱ ᛞᛁᚢᛁᛞᛖᚱ ᛜ ᚱᚨᚾᚷᛖ(2, ᚾᚾ) {
        ᛁ ᚾᚾ % ᛞᛁᚢᛁᛞᛖᚱ == 0 {
            ᚷ ᚾ;
        }
    }
    ᚾᚾ > 1
}

ᛈᚱᛁᚾᛏᛚᚾ(ᛊᛏᚱ(ᚱᚨᚾᚷᛖ(30).ᚠᛁᛚᛏᛖᚱ(ᛁᛊ_ᛈᚱᛁᛗᛖ)));
```

```text
[2, 3, 5, 7, 11, 13, 17, 19, 23, 29]
```

## Start

You need [Rust](https://rustup.rs). The toolchain is pinned and there is nothing else to download.

```sh
git clone https://github.com/StressTestor/Erilaz
cd Erilaz
cargo install --path crates/erilaz

erilaz run examples/02_recursion.erz
erilaz repl
```

## Type it on a normal keyboard

Nobody has a rune keyboard. The same program can be written in ASCII, and the two spellings can be mixed in one file:

```erz
fehu \is_prime(\nn: \int) -> \bool {
    raido \diuider ingwaz \range(2, \nn) {
        isaz \nn % \diuider == 0 {
            gebo naudiz;
        }
    }
    \nn > 1
}

\println(\str(\range(30).\filter(\is_prime)));
```

```text
[2, 3, 5, 7, 11, 13, 17, 19, 23, 29]
```

* **A keyword** is the name of its rune. `gebo` is ᚷ and returns, `raido` is ᚱ and loops, `isaz` is ᛁ and asks.
* **A name** is a backslash and one key for each rune. `\fib` is ᚠᛁᛒ.
* **`erilaz fmt`** turns either spelling into the canonical one, in runes. `erilaz fmt --ascii` goes the other way, and back again gives the same file, byte for byte.

| Rune | Key | Keyword | It is | | Rune | Key | Keyword | It is |
|---|---|---|---|---|---|---|---|---|
| ᚠ | `f` | `fehu` | function | | ᛇ | `y` | `iwaz` | reserved |
| ᚢ | `u` | `uruz` | mutable | | ᛈ | `p` | `pertho` | reserved |
| ᚦ | `x` | `thurisaz` | reserved | | ᛉ | `z` | `algiz` | reserved |
| ᚨ | `a` | `ansuz` | enum | | ᛊ | `s` | `sowilo` | struct |
| ᚱ | `r` | `raido` | loop | | ᛏ | `t` | `tiwaz` | true |
| ᚲ | `k` | `kauna` | continue | | ᛒ | `b` | `berkanan` | break |
| ᚷ | `g` | `gebo` | return | | ᛖ | `e` | `ehwaz` | else |
| ᚹ | `w` | `wunjo` | reserved | | ᛗ | `m` | `mannaz` | match |
| ᚺ | `h` | `haglaz` | reserved | | ᛚ | `l` | `laukaz` | let |
| ᚾ | `n` | `naudiz` | false | | ᛜ | `q` | `ingwaz` | in |
| ᛁ | `i` | `isaz` | if | | ᛞ | `d` | `dagaz` | reserved |
| ᛃ | `j` | `jeran` | reserved | | ᛟ | `o` | `othalan` | reserved |

There are 24 runes and 26 letters, so there is no `c` and no `v`. A divisor is a `\diuider`, a stack is a `\stakk`, and the color of this language, golden lichen, is a `\likhen`. You get used to it faster than you should.

## What it is like

**A match has to handle every case.** Leave one out and the program does not start.

```erz
ansuz \shape { \dot, \box(\float, \float), \ring(\float) }

fehu \area(\shape: \shape) -> \float {
    mannaz \shape {
        \dot => 0.0,
        \box(\width, \height) => \width * \height,
        \ring(\radius) => 3.14159 * \radius * \radius,
    }
}

\println(\str([\dot, \box(2.0, 3.0), \ring(1.0)].\map(\area)));
```

```text
[0.0, 6.0, 3.14159]
```

**Absence is an `\option` and failure is a `\result`.** JSON from outside becomes a typed value or an error that says where.

```erz
sowilo \stone { \name: \str, \year: \int }

raido \text ingwaz [`{"name": "Rök", "year": 800}`, `{"name": "Jelling", "year": "965"}`] {
    laukaz \read: \result<\stone, \str> = \json_parse(\text).\unwrap().\dekode();
    \println(mannaz \read {
        \ok(\stone) => \stone.\name + ", around " + \str(\stone.\year),
        \err(\why) => "not a stone: " + \why,
    });
}
```

```text
Rök, around 800
not a stone: field `year`: expected an int, found a str
```

**Copies are copies.** Nothing is shared that can change, so nothing changes behind your back.

```erz
laukaz uruz \ships = ["Skidbladnir"];
laukaz \before = \ships;
\ships.\push("Naglfar");
\println(\str(\before) + " " + \str(\ships));
```

```text
["Skidbladnir"] ["Skidbladnir", "Naglfar"]
```

**There is a third way to write a number.** `0y` takes the digits of the Younger Futhark. The mapping from 0 to F is a convention of this language and nothing a Viking would recognize.

```erz
\println(\str(0yᛦᛦ) + " " + \str(0yᛅᚱᛁᛁᚢᚠ == 0x948810));
```

```text
255 ᛏ
```

There are twelve programs in [`examples/`](examples), each in runes and in ASCII, and 113 functions in the [standard library](SPEC.md#11-standard-library).

## Security

A script can print and read its input. Anything else has to be granted when it is started:

```console
$ erilaz check --grants examples/08_read_file.erz
read   examples/08_read_file.erz:3:3     \read_text   "examples/data/stones.txt"
read   examples/08_read_file.erz:14:13   \read_text   "examples/data/lost.txt"

$ erilaz run --allow-read=examples/data examples/08_read_file.erz
```

`check --grants` runs nothing and leaves nothing out: a script has no other way to reach a file or a variable than the names it lists.

* **Paths.** Links and `..` are followed before the check. A text from input is no path: it becomes one through `\to_path` or `\join_path`, and both can refuse it.
* **Printing.** Control characters are written as escapes, so a hostile line of input cannot drive your terminal.
* **Source.** Nothing in a file may be invisible. Bidirectional controls, zero-width characters and tag characters are errors, in comments too.
* **Secrets.** A `\sealed` value prints as `<sealed>`, has no `==` and no JSON form.
* **Budgets.** `--max-steps` and `--max-memory` end a run that hostile input keeps going.

**The threat model is a trusted script over hostile input.** That is the whole promise. Do not run a script you do not trust: grants limit what a mistake in your script can reach, and they are not a sandbox against its author. Types do not make hostile input safe, and an interpreter in Rust is not an isolation boundary. Between checking a path and opening it there is a gap that someone who can write into a granted directory could use. [Section 13 of the spec](SPEC.md#13-privilege-model) has the details.

Nobody outside this repository has audited it.

## The command

| Command | What it does |
|---|---|
| `erilaz run [grants] <file.erz> [arguments]` | check a script, then run it |
| `erilaz check [--grants] <file.erz>` | check it and run nothing |
| `erilaz fmt [--check] [--ascii] <paths>` | write it in its canonical form |
| `erilaz repl [grants]` | try things out; `:help` lists the commands |

Grants are `--allow-read=<path>`, `--allow-write=<path>` and `--allow-env=<NAME>`. The exit code says what happened: 2 is an error in the program, which did not run, 3 a runtime error, 4 a missing grant.

## What v0 does not do

* **No modules, packages, or generics of your own.** A program is one file. `\list`, `\map`, `\option` and `\result` are the only types with parameters.
* **No network, no processes, no FFI, no concurrency.** Each would need a grant that means something, and v0 has none for them.
* **No ciphers, signatures or random numbers.** There is SHA-256 and HMAC-SHA-256, tested against the published vectors. The others are easy to get wrong in ways no test shows.
* **No bytecode and no tuning for speed.** The interpreter walks the tree. It is fine for scripts and wrong for number crunching.
* **No stability.** The language can change in any commit until there is a 1.0.

## How it holds together

`scripts/verify.sh` proves every item of the [definition of done](GOAL.md#9-definition-of-done) and exits nonzero when one fails. Every program in this file is run by a test, and so is every one in `examples/`. The tables of the spec are compared with the tables in the code.

| | |
|---|---|
| [`SPEC.md`](SPEC.md) | the language: grammar, types, evaluation, library, limits, diagnostics |
| [`DECISIONS.md`](DECISIONS.md) | every choice, with its reason and where to change it |
| [`PROGRESS.md`](PROGRESS.md) | what is proven, by which command, and what went wrong on the way |
| [`GOAL.md`](GOAL.md) | the brief it was built from |

```text
source ─► erilaz-lexer ─► erilaz-syntax ─► erilaz-checker ─► erilaz-runtime
                               │                                   │
                          erilaz-fmt                      erilaz-capability
                                                      (the only crate that opens files)
```
