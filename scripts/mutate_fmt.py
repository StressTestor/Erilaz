#!/usr/bin/env python3
"""Validation of the formatter's tests by mutation.

Each mutation breaks one rule of the layout, of the walk of the tree, of the alphabet
table or of the lexer's rule on characters that cannot be seen. The name of the script
is that of its first subject, the formatter. The suite must fail for every one of them: a test that passes on a broken rule
proves nothing about the rule (DECISIONS.md, Testing).

The repository is never changed. The script copies the workspace to a directory of its
own, applies one mutation at a time to the copy and runs the tests there.

    python3 scripts/mutate_fmt.py             every mutation; exit 1 if one survives
    python3 scripts/mutate_fmt.py --check     only check that every mutation still applies
    python3 scripts/mutate_fmt.py NAME...     the mutations whose number or name is given

It needs python3 (standard library only) and the cargo of rust-toolchain.toml. The copy
and its build are in target/mutation, or in $ERILAZ_MUTATION_DIR.

A mutation is one exact text in one file, replaced by another. The text must stand in
the file exactly once: when the code is rewritten and the text is gone, the script fails
before it runs anything, and the mutation has to be written again for the new code.
"""

import os
import shutil
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DOC = "crates/erilaz-fmt/src/doc.rs"
PRINTER = "crates/erilaz-fmt/src/printer.rs"
RUNES = "crates/erilaz-core/src/runes.rs"
DIAG = "crates/erilaz-core/src/diag.rs"
SPAN = "crates/erilaz-core/src/span.rs"
LEXER = "crates/erilaz-lexer/src/lib.rs"

# The tests, in the order of the build, the long ones last. The run of a mutation stops at
# the first that fails.
COMMANDS = [
    ["cargo", "test", "-q", "-p", "erilaz-core"],
    ["cargo", "test", "-q", "-p", "erilaz-lexer"],
    ["cargo", "test", "-q", "-p", "erilaz-fmt", "--lib"],
    ["cargo", "test", "-q", "-p", "erilaz-fmt", "--test", "fmt_tests"],
    ["cargo", "test", "-q", "-p", "erilaz-syntax"],
    ["cargo", "test", "-q", "-p", "erilaz-fmt", "--test", "fmt_props"],
    ["cargo", "test", "-q", "-p", "erilaz-fmt", "--test", "fmt_comments"],
]

# (name, file, the text as it stands, the text that breaks the rule)
MUTATIONS = [
    # ---- the measurement of a line (doc.rs, `fits`) ------------------------------------
    (
        "a line may be one column longer than the width",
        DOC,
        "        if text && col > width {\n            // The first line of the group decides at once.",
        "        if text && col > width.saturating_add(1) {\n            // The first line of the group decides at once.",
    ),
    (
        "a space the line ends with makes it too long (seed 422853)",
        DOC,
        "        if text && col > width {\n            // The first line of the group decides at once.",
        "        if col > width {\n            // The first line of the group decides at once.",
    ),
    (
        "a leading group is measured up to its first break only (seed 634207)",
        DOC,
        "    let mut none_ahead = !to_first_break;",
        "    let mut none_ahead = true;",
    ),
    (
        "a comment that ends a line of a leading group takes room on it (seed 215618)",
        DOC,
        "                if piece.comment && comment_ends_the_line {",
        "                if piece.comment && comment_ends_the_line && piece.cols == 0 {",
    ),
    (
        "a line with no break of the group breaks the group",
        DOC,
        "            if !below || breaks_here {\n                return false;",
        "            if true {\n                return false;",
    ),
    (
        "the last comment of a document, with nothing after it, takes room",
        DOC,
        "                if piece.multiline || (piece.comment && the_line_ends(&probe, stack, next)) {",
        "                if piece.multiline {",
    ),
    (
        "a comment that ends its line takes room",
        DOC,
        "fn the_line_ends(probe: &[Item], stack: &[Item], next: usize) -> bool {\n",
        "fn the_line_ends(probe: &[Item], stack: &[Item], next: usize) -> bool {\n    if next < usize::MAX {\n        return false;\n    }\n",
    ),
    (
        "the gap before a comment is measured as one column",
        DOC,
        "                    let want = if bracket { 1 } else { 2 };",
        "                    let want = if bracket { 1 } else { 1 };",
    ),
    (
        "a line break written already breaks the group again",
        DOC,
        "                if fresh >= *n {\n                    // nothing",
        "                if false {\n                    // nothing",
    ),
    (
        "a leading group is broken by what breaks inside it",
        DOC,
        "let mode = if fits(&out, &stack, inner, item.indent, width, true, &mut memo) {",
        "let mode = if fits(&out, &stack, inner, item.indent, width, false, &mut memo) {",
    ),
    # ---- the rendering (doc.rs, `render` and `Out`) -----------------------------------
    (
        "the gap before a comment is written as one space",
        DOC,
        "        let want = if self.bracket { 1 } else { 2 };",
        "        let want = if self.bracket { 1 } else { 1 };",
    ),
    (
        "the line break of a group on one line is no space",
        DOC,
        "                    if *item.doc == Doc::Line {\n                        out.space();",
        "                    if *item.doc == Doc::SoftLine {\n                        out.space();",
    ),
    (
        "the trailing comma is written on one line and not on several",
        DOC,
        "                if item.mode == Mode::Broken {\n                    out.comma();",
        "                if item.mode == Mode::Flat {\n                    out.comma();",
    ),
    (
        "a closer is not tight against what precedes it",
        DOC,
        "            Doc::Close(inner) => {\n                out.tight();",
        "            Doc::Close(inner) => {",
    ),
    (
        "the lines inside a nest are not indented",
        DOC,
        "            Doc::Nest(n, inner) => stack.push(Item {\n                doc: inner,\n                indent: item.indent.saturating_add(*n),\n                mode: item.mode,\n                direct: false,",
        "            Doc::Nest(n, inner) => stack.push(Item {\n                doc: inner,\n                indent: item.indent.saturating_add(*n).saturating_sub(*n),\n                mode: item.mode,\n                direct: false,",
    ),
    (
        "a value that stays on the line of `=` is indented all the same",
        DOC,
        "                    Mode::Flat => item.indent,\n                },\n                mode: item.mode,\n                direct: false,",
        "                    Mode::Flat => item.indent.saturating_add(*n),\n                },\n                mode: item.mode,\n                direct: false,",
    ),
    (
        "two blank lines are kept",
        DOC,
        "        Doc::Newlines(n.clamp(1, 2))",
        "        Doc::Newlines(n.clamp(1, 3))",
    ),
    (
        "a piece is as wide as its bytes",
        DOC,
        "            None => text.chars().count(),\n        };\n        Piece::make(text, cols)",
        "            None => text.len(),\n        };\n        Piece::make(text, cols)",
    ),
    # ---- the walk of the tree (printer.rs) ---------------------------------------------
    (
        "a keyword is measured as it is written, not as its rune",
        PRINTER,
        "            TokenKind::Keyword(kw) => Ok(Piece::wide(kw.text(self.style), 1)),",
        "            TokenKind::Keyword(kw) => Ok(Piece::new(kw.text(self.style))),",
    ),
    (
        "a name is measured as it is written, not as its runes",
        PRINTER,
        "            TokenKind::Ident(name) => Ok(Piece::wide(\n                ident_text(name, self.style),\n                name.chars().count(),\n            )),",
        "            TokenKind::Ident(name) => Ok(Piece::new(ident_text(name, self.style))),",
    ),
    (
        "a comment trails its line after one space",
        PRINTER,
        "        let before = if comment.nl_before == 0 {\n            Doc::gap()",
        "        let before = if comment.nl_before == 0 {\n            Doc::space()",
    ),
    (
        "the operands of a broken chain are not indented",
        PRINTER,
        "        Ok(Doc::lead(vec![first, Doc::nest(FMT_INDENT, rest)]))",
        "        Ok(Doc::lead(vec![first, Doc::nest(0, rest)]))",
    ),
    (
        "a value below its `=` is not indented",
        PRINTER,
        "    Doc::lead(vec![Doc::nest_if_broken(\n        FMT_INDENT,\n        vec![Doc::line(), value],\n    )])",
        "    Doc::lead(vec![Doc::nest_if_broken(\n        0,\n        vec![Doc::line(), value],\n    )])",
    ),
    (
        "two statements share a line after a comment",
        PRINTER,
        "                    Ok(Doc::concat(vec![comments, Doc::newlines(1), doc]))",
        "                    Ok(Doc::concat(vec![comments, Doc::space(), doc]))",
    ),
    (
        "a pair of parentheses the tree needs is dropped",
        PRINTER,
        "            ExprKind::Binary { op, .. } => op.binding_power() <= bp,",
        "            ExprKind::Binary { op, .. } => op.binding_power() < bp,",
    ),
    (
        "a broken list has no comma after its last item",
        PRINTER,
        "            parts.push(trailing);\n            parts.push(Doc::trailing_comma());",
        "            parts.push(trailing);",
    ),
    (
        "the closing bracket of a broken list stays on the line of the last item",
        PRINTER,
        "            Doc::concat(vec![Doc::nest(FMT_INDENT, parts), Doc::soft_line()])",
        "            Doc::concat(vec![Doc::nest(FMT_INDENT, parts)])",
    ),
    (
        "an empty block is written without its space",
        PRINTER,
        "                parts.push(Doc::space());\n                parts.push(close);\n                return Ok(Doc::concat(parts));",
        "                parts.push(close);\n                return Ok(Doc::concat(parts));",
    ),
    (
        "the blank line between two statements is dropped",
        PRINTER,
        "                    .map_or(token.nl_before, |c| c.nl_before)\n                    .max(1),",
        "                    .map_or(token.nl_before, |c| c.nl_before)\n                    .clamp(1, 1),",
    ),
    (
        "the file ends without a line break",
        PRINTER,
        "    if !text.is_empty() {\n        text.push('\\n');\n    }\n    Ok(text)",
        "    if !text.is_empty() {\n        text.push(' ');\n        text.pop();\n    }\n    Ok(text)",
    ),
    # ---- what cannot be seen (diag.rs, span.rs, the lexer) ------------------------------
    (
        "a zero-width space is allowed in source",
        DIAG,
        "            | '\\u{200B}'..='\\u{200F}'\n            | '\\u{2028}'..='\\u{202E}'",
        "            | '\\u{200C}'..='\\u{200F}'\n            | '\\u{2028}'..='\\u{202E}'",
    ),
    (
        "the code points reserved for invisible characters are allowed in source",
        DIAG,
        "            | '\\u{E0000}'..='\\u{E0FFF}'\n    )\n}\n\n/// Is this a formatting character?",
        "            | '\\u{E0001}'\n            | '\\u{E0020}'..='\\u{E007F}'\n    )\n}\n\n/// Is this a formatting character?",
    ),
    (
        "an echo escapes the control and format characters only",
        DIAG,
        "            c if is_hidden(c) || is_format(c) => {",
        "            c if c.is_control() || is_format(c) => {",
    ),
    (
        "the source is not searched for what cannot be seen",
        LEXER,
        "    if let Some((at, c)) = hidden_character(text) {",
        "    if let Some((at, c)) = hidden_character(\"\") {",
    ),
    (
        "a carriage return alone is allowed in source",
        LEXER,
        "            '\\r' => matches!(chars.peek(), Some((_, '\\n'))),",
        "            '\\r' => true,",
    ),
    (
        "a byte order mark is allowed anywhere in source",
        LEXER,
        "            '\\u{FEFF}' => at == 0,",
        "            '\\u{FEFF}' => true,",
    ),
    (
        "a bidirectional control has the code of the other invisible characters",
        LEXER,
        "    if is_bidi_control(c) {\n        return bidi_error(c, span);\n    }",
        "    if false {\n        return bidi_error(c, span);\n    }",
    ),
    (
        "a carriage return alone ends a line of a diagnostic",
        SPAN,
        "            if c == '\\n' {\n                line_starts.push(next_offset(i));",
        "            if c == '\\n' || c == '\\r' {\n                line_starts.push(next_offset(i));",
    ),
    # ---- the alphabet table (runes.rs) --------------------------------------------------
    (
        "the rune of `sowilo` is its look-alike, U+16B8",
        RUNES,
        "        ch: '\u16ca',\n        alias: \"sowilo\",",
        "        ch: '\u16b8',\n        alias: \"sowilo\",",
    ),
    (
        "the alias of the rune of `gebo` is misspelled",
        RUNES,
        "        alias: \"gebo\",",
        "        alias: \"gibo\",",
    ),
    (
        "the escape key of `dagaz` is another letter",
        RUNES,
        "        key: 'd',",
        "        key: 'v',",
    ),
]


def work_dir():
    return os.environ.get("ERILAZ_MUTATION_DIR") or os.path.join(ROOT, "target", "mutation")


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def write(path, text):
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)


def check_all_apply():
    """Every mutation names a text that stands in its file exactly once."""
    bad = []
    for number, (name, file, old, new) in enumerate(MUTATIONS, 1):
        found = read(os.path.join(ROOT, file)).count(old)
        if found != 1:
            bad.append(f"{number:2} {name}: its text stands {found} times in {file}")
        if old == new:
            bad.append(f"{number:2} {name}: it changes nothing")
    return bad


def copy_tree(tree):
    """A fresh copy of the workspace. The files are written, not copied with their dates:
    cargo rebuilds what is newer than its last build, and the build directory may hold
    the build of the last mutation of an earlier run. A copy with the old dates would
    look older than that build, and the tests would run on the mutation."""
    if os.path.isdir(tree):
        shutil.rmtree(tree)
    os.makedirs(tree)
    # SPEC.md is part of the build: the tests of erilaz-core hold the code to its tables
    for name in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "SPEC.md"]:
        shutil.copyfile(os.path.join(ROOT, name), os.path.join(tree, name))
    shutil.copytree(
        os.path.join(ROOT, "crates"),
        os.path.join(tree, "crates"),
        copy_function=shutil.copyfile,
    )


def run_tests(tree, target):
    """The first command that fails, or None. Returns (verdict, command, detail)."""
    env = dict(os.environ, CARGO_TARGET_DIR=target)
    for command in COMMANDS:
        done = subprocess.run(command, cwd=tree, env=env, capture_output=True, text=True)
        if done.returncode == 0:
            continue
        output = done.stdout + done.stderr
        if "could not compile" in output or "error[E" in output:
            return ("does not compile", command, output[-1500:])
        failed = [line.strip() for line in output.splitlines() if line.endswith("--- FAILED")]
        if not failed:
            failed = [line.strip() for line in output.splitlines() if "panicked at" in line]
        return ("caught", command, failed[0] if failed else "a test failed")
    return ("passed", None, "")


def main():
    args = sys.argv[1:]
    bad = check_all_apply()
    if bad:
        print("mutations that no longer apply:")
        for line in bad:
            print("  " + line)
        return 2
    if args == ["--check"]:
        print(f"{len(MUTATIONS)} mutations, each applies exactly once")
        return 0
    chosen = []
    for number, mutation in enumerate(MUTATIONS, 1):
        if not args or str(number) in args or any(a in mutation[0] for a in args if not a.isdigit()):
            chosen.append((number, mutation))
    if not chosen:
        print("no mutation matches", args)
        return 2

    work = work_dir()
    tree = os.path.join(work, "tree")
    target = os.path.join(work, "target")
    copy_tree(tree)
    print(f"copy of the workspace: {tree}")

    began = time.time()
    verdict, command, detail = run_tests(tree, target)
    if verdict != "passed":
        print(f"the tests do not pass before any mutation: {verdict} in `{' '.join(command)}`\n{detail}")
        return 2
    print(f"unchanged: every test passes ({time.time() - began:.0f} s)\n")

    survived = []
    broken = []
    for number, (name, file, old, new) in chosen:
        path = os.path.join(tree, file)
        pristine = read(os.path.join(ROOT, file))
        # the date of the file must be later than the last build, also where the file
        # system keeps dates to the second only
        time.sleep(1.1)
        write(path, pristine.replace(old, new))
        began = time.time()
        verdict, command, detail = run_tests(tree, target)
        write(path, pristine)
        took = time.time() - began
        if verdict == "caught":
            where = " ".join(command[3:])
            print(f"{number:2} caught    {name}\n             by {where}: {detail} ({took:.0f} s)")
        elif verdict == "passed":
            survived.append(number)
            print(f"{number:2} SURVIVED  {name} ({took:.0f} s)")
        else:
            broken.append(number)
            print(f"{number:2} INVALID   {name}: {verdict}\n{detail}")
        sys.stdout.flush()

    print()
    print(f"{len(chosen)} mutations: {len(chosen) - len(survived) - len(broken)} caught, "
          f"{len(survived)} survived, {len(broken)} invalid")
    if survived:
        print("survived:", survived)
    if broken:
        print("invalid:", broken)
    return 1 if survived or broken else 0


if __name__ == "__main__":
    sys.exit(main())
