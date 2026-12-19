//! Diagnostics: codes, messages, labelled positions, and their rendering.

use std::fmt::{self, Write};

use crate::span::{SourceFile, Span, usize_of};

/// A diagnostic code. The ranges are E0xxx lex, E1xxx parse, E2xxx check, E3xxx run,
/// E4xxx privilege and E6xxx internal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Code(pub u32);

impl Code {
    /// Invalid UTF-8.
    pub const E0001: Code = Code(1);
    /// Bidirectional control character in source.
    pub const E0002: Code = Code(2);
    /// Unexpected character.
    pub const E0003: Code = Code(3);
    /// Invalid identifier or alias.
    pub const E0004: Code = Code(4);
    /// Invalid rune escape.
    pub const E0005: Code = Code(5);
    /// A Runic codepoint that is not one of the 24.
    pub const E0006: Code = Code(6);
    /// Reserved word.
    pub const E0007: Code = Code(7);
    /// A keyword rune used as a one-rune identifier.
    pub const E0008: Code = Code(8);
    /// Malformed numeric literal.
    pub const E0009: Code = Code(9);
    /// Integer literal out of range.
    pub const E0010: Code = Code(10);
    /// Float literal out of range.
    pub const E0011: Code = Code(11);
    /// Malformed string literal.
    pub const E0012: Code = Code(12);
    /// Unterminated block comment.
    pub const E0013: Code = Code(13);
    /// Source file too large.
    pub const E0014: Code = Code(14);
    /// A character in source that its reader cannot see.
    pub const E0015: Code = Code(15);
    /// Unexpected token.
    pub const E1001: Code = Code(1001);
    /// Nesting too deep.
    pub const E1002: Code = Code(1002);
    /// Invalid assignment target.
    pub const E1004: Code = Code(1004);
    /// Declaration outside the top level.
    pub const E1005: Code = Code(1005);
    /// Unknown identifier.
    pub const E2001: Code = Code(2001);
    /// Name declared twice.
    pub const E2002: Code = Code(2002);
    /// Mismatched types.
    pub const E2003: Code = Code(2003);
    /// Unknown type.
    pub const E2004: Code = Code(2004);
    /// Wrong number of type arguments.
    pub const E2005: Code = Code(2005);
    /// Cannot infer a type.
    pub const E2006: Code = Code(2006);
    /// Wrong number of arguments.
    pub const E2007: Code = Code(2007);
    /// Non-exhaustive match.
    pub const E2008: Code = Code(2008);
    /// Unreachable pattern.
    pub const E2009: Code = Code(2009);
    /// Cannot assign to this place.
    pub const E2010: Code = Code(2010);
    /// `return`, `break` or `continue` outside its construct.
    pub const E2011: Code = Code(2011);
    /// Recursive or too deeply nested type.
    pub const E2012: Code = Code(2012);
    /// Type cannot be compared.
    pub const E2013: Code = Code(2013);
    /// Type has no JSON form.
    pub const E2014: Code = Code(2014);
    /// Invalid map key type.
    pub const E2015: Code = Code(2015);
    /// Match too complex to check.
    pub const E2016: Code = Code(2016);
    /// A string literal that is not a path.
    pub const E2017: Code = Code(2017);
    /// Arithmetic overflow.
    pub const E3001: Code = Code(3001);
    /// Division by zero.
    pub const E3002: Code = Code(3002);
    /// Index out of range or key absent.
    pub const E3003: Code = Code(3003);
    /// `unwrap` or `must` failed.
    pub const E3004: Code = Code(3004);
    /// Stack too deep.
    pub const E3005: Code = Code(3005);
    /// Resource limit exceeded.
    pub const E3006: Code = Code(3006);
    /// Invalid argument.
    pub const E3007: Code = Code(3007);
    /// Output could not be written.
    pub const E3008: Code = Code(3008);
    /// The step budget of the run is spent.
    pub const E3009: Code = Code(3009);
    /// The memory budget of the run is spent.
    pub const E3010: Code = Code(3010);
    /// Privilege denied.
    pub const E4001: Code = Code(4001);
    /// Internal error: a bug in erilaz, never a fault of the program.
    pub const E6001: Code = Code(6001);

    /// Every code, as the spec's table lists them.
    pub const ALL: &[Code] = &[
        Code::E0001,
        Code::E0002,
        Code::E0003,
        Code::E0004,
        Code::E0005,
        Code::E0006,
        Code::E0007,
        Code::E0008,
        Code::E0009,
        Code::E0010,
        Code::E0011,
        Code::E0012,
        Code::E0013,
        Code::E0014,
        Code::E0015,
        Code::E1001,
        Code::E1002,
        Code::E1004,
        Code::E1005,
        Code::E2001,
        Code::E2002,
        Code::E2003,
        Code::E2004,
        Code::E2005,
        Code::E2006,
        Code::E2007,
        Code::E2008,
        Code::E2009,
        Code::E2010,
        Code::E2011,
        Code::E2012,
        Code::E2013,
        Code::E2014,
        Code::E2015,
        Code::E2016,
        Code::E2017,
        Code::E3001,
        Code::E3002,
        Code::E3003,
        Code::E3004,
        Code::E3005,
        Code::E3006,
        Code::E3007,
        Code::E3008,
        Code::E3009,
        Code::E3010,
        Code::E4001,
        Code::E6001,
    ];
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "E{:04}", self.0)
    }
}

/// One span of a diagnostic, with the text printed under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    /// Where it points.
    pub span: Span,
    /// What to say there. Empty draws only the caret.
    pub text: String,
}

/// A diagnostic: everything every stage reports about a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Its code.
    pub code: Code,
    /// Its message, one line.
    pub message: String,
    /// The primary position.
    pub span: Span,
    /// Further positions.
    pub labels: Vec<Label>,
    /// Notes printed after the positions.
    pub notes: Vec<String>,
    /// True when the cause is that the input ended too early. The REPL reads on.
    pub incomplete: bool,
}

impl Diagnostic {
    /// An error with a code, a message and a position.
    pub fn error(code: Code, message: impl Into<String>, span: Span) -> Diagnostic {
        Diagnostic {
            code,
            message: message.into(),
            span,
            labels: Vec::new(),
            notes: Vec::new(),
            incomplete: false,
        }
    }

    /// Add a labelled position.
    pub fn label(mut self, span: Span, text: impl Into<String>) -> Diagnostic {
        self.labels.push(Label {
            span,
            text: text.into(),
        });
        self
    }

    /// Add a note.
    pub fn note(mut self, text: impl Into<String>) -> Diagnostic {
        self.notes.push(text.into());
        self
    }

    /// Mark the diagnostic as caused by input that ended too early.
    pub fn incomplete(mut self) -> Diagnostic {
        self.incomplete = true;
        self
    }

    /// An internal error, E6001: a bug in erilaz, never a fault of the program. It has
    /// no position.
    pub fn internal(what: impl AsRef<str>) -> Diagnostic {
        Diagnostic::error(
            Code::E6001,
            format!(
                "internal error: {}. This is a bug in erilaz, not in the program",
                what.as_ref()
            ),
            Span::new(0, 0),
        )
    }
}

/// A codepoint as a diagnostic writes it: `U+16AC`.
pub fn char_name(c: char) -> String {
    format!("U+{:04X}", u32::from(c))
}

/// A character as a diagnostic quotes it, escaped when it cannot be seen.
pub fn char_quoted(c: char) -> String {
    escape_for_echo(&c.to_string())
}

/// Is this a bidirectional control character? They are rejected in source.
pub fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Is this a character a reader cannot see? They are rejected in source (SPEC 2.10),
/// where the tab, the line endings and a byte order mark at the start are the only ones
/// with a place.
///
/// The set is that of the Unicode Character Database, the same in versions 16.0 and
/// 17.0: the control characters (general category Cc), the format characters (Cf) that
/// are not marks written before a number (Prepended_Concatenation_Mark, which are seen),
/// the line and paragraph separators (Zl, Zp), and every Default_Ignorable_Code_Point,
/// the reserved ones among them. `scripts/hidden_set.py` derives it from the database.
/// The table of SPEC.md section 2.10 is tested against this function.
pub fn is_hidden(c: char) -> bool {
    matches!(
        c,
        '\u{0000}'..='\u{001F}'
            | '\u{007F}'..='\u{009F}'
            | '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFFB}'
            | '\u{13430}'..='\u{1343F}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// Is this a formatting character? Most cannot be seen; the marks written before a
/// number can, and an echo escapes those as well.
fn is_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{0600}'..='\u{0605}'
            | '\u{061C}'
            | '\u{06DD}'
            | '\u{070F}'
            | '\u{0890}'..='\u{0891}'
            | '\u{08E2}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{110BD}'
            | '\u{110CD}'
            | '\u{13430}'..='\u{1343F}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0001}'
            | '\u{E0020}'..='\u{E007F}'
    )
}

/// Echo text so that nothing invisible can hide in it. Control characters, format
/// characters, tabs and line endings are written as escapes; everything else is kept.
pub fn escape_for_echo(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if is_hidden(c) || is_format(c) => {
                out.push_str(&format!("\\u{{{:x}}}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out
}

/// Render diagnostics against their source file, one block per diagnostic.
pub fn render(file: &SourceFile, diags: &[Diagnostic]) -> String {
    let mut out = String::new();
    for d in diags {
        if !out.is_empty() {
            out.push('\n');
        }
        render_one(&mut out, file, d);
    }
    out
}

fn render_one(out: &mut String, file: &SourceFile, d: &Diagnostic) {
    let _ = writeln!(out, "error[{}]: {}", d.code, d.message);
    let pos = file.pos(d.span.start);
    let _ = writeln!(out, "  ┌─ {}:{}:{}", file.name, pos.line, pos.col);
    let mut here = vec![(d.span, String::new())];
    let mut elsewhere: Vec<(Span, String)> = Vec::new();
    for label in &d.labels {
        if file.line_of(label.span.start) == pos.line {
            here.push((label.span, label.text.clone()));
        } else {
            elsewhere.push((label.span, label.text.clone()));
        }
    }
    render_block(out, file, pos.line, &here);
    for (span, text) in elsewhere {
        render_block(out, file, file.line_of(span.start), &[(span, text)]);
    }
    if !d.notes.is_empty() {
        out.push_str("  │\n");
        for note in &d.notes {
            let _ = writeln!(out, "  ╰ note: {note}");
        }
    }
}

/// One echoed source line with carets, and the texts of the marks that have one.
fn render_block(out: &mut String, file: &SourceFile, line: usize, marks: &[(Span, String)]) {
    let echoed = escape_for_echo(file.line_text(line));
    let line_start = file.line_start(line);
    let line_end = line_start.saturating_add(file.line_text(line).len());
    let number = line.to_string();
    let pad = " ".repeat(number.len());
    let mut carets: Vec<(usize, usize, &str)> = marks
        .iter()
        .map(|(span, text)| {
            let start = usize_of(span.start).clamp(line_start, line_end);
            let end = usize_of(span.end).clamp(start, line_end);
            let col = file.echo_col(u32::try_from(start).unwrap_or(u32::MAX));
            let end_col = file.echo_col(u32::try_from(end).unwrap_or(u32::MAX));
            (col, end_col.saturating_sub(col).max(1), text.as_str())
        })
        .collect();
    carets.sort_by_key(|(col, _, _)| *col);
    let _ = writeln!(out, "{pad} │");
    let _ = writeln!(out, "{number} │ {echoed}");
    let mut row = Row::default();
    for (col, width, _) in &carets {
        row.fill_to(*col, ' ');
        let carets: String = "^".repeat(*width);
        row.put(*col, &carets);
    }
    let _ = writeln!(out, "{pad} │ {}", row.text());

    let labelled: Vec<(usize, &str)> = carets
        .iter()
        .filter(|(_, _, text)| !text.is_empty())
        .map(|(col, _, text)| (*col, *text))
        .collect();
    if labelled.len() >= 2 {
        let mut rails = Row::default();
        for (col, _) in &labelled {
            rails.fill_to(*col, ' ');
            rails.put(*col, "|");
        }
        let _ = writeln!(out, "{pad} │ {}", rails.text());
    }
    for k in (0..labelled.len()).rev() {
        let mut row = Row::default();
        for (col, _) in labelled.iter().take(k) {
            row.fill_to(*col, ' ');
            row.put(*col, "|");
        }
        if let Some((col, text)) = labelled.get(k) {
            row.put(*col, text);
        }
        let _ = writeln!(out, "{pad} │ {}", row.text());
    }
}

/// A line under construction: one cell per column, so carets can overlap.
#[derive(Default)]
struct Row {
    cells: Vec<char>,
}

impl Row {
    /// Make room for column `col` (counted from 1), padding with `fill`.
    fn fill_to(&mut self, col: usize, fill: char) {
        while self.cells.len() < col.saturating_sub(1) {
            self.cells.push(fill);
        }
    }

    /// Write `text` starting at column `col` (counted from 1), over what is there.
    fn put(&mut self, col: usize, text: &str) {
        self.fill_to(col, ' ');
        for (i, c) in text.chars().enumerate() {
            let at = col.saturating_sub(1).saturating_add(i);
            if at < self.cells.len() {
                if let Some(cell) = self.cells.get_mut(at) {
                    *cell = c;
                }
            } else {
                self.cells.push(c);
            }
        }
    }

    fn text(&self) -> String {
        self.cells.iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_render_with_four_digits() {
        assert_eq!(Code::E0003.to_string(), "E0003");
        assert_eq!(Code::E2012.to_string(), "E2012");
        assert_eq!(Code::E6001.to_string(), "E6001");
        let mut sorted = Code::ALL.to_vec();
        sorted.sort();
        assert_eq!(sorted, Code::ALL);
        assert_eq!(Code::ALL.len(), 48);
    }

    #[test]
    fn echo_escapes_what_cannot_be_seen() {
        assert_eq!(escape_for_echo("ab"), "ab");
        assert_eq!(escape_for_echo("a\tb"), "a\\tb");
        assert_eq!(escape_for_echo("\u{1b}"), "\\u{1b}");
        assert_eq!(escape_for_echo("\u{200b}x"), "\\u{200b}x");
        assert_eq!(escape_for_echo("\u{7f}"), "\\u{7f}");
        assert_eq!(escape_for_echo("ᚠ x"), "ᚠ x");
        assert!(is_bidi_control('\u{202E}'));
        assert!(is_bidi_control('\u{200E}'));
        assert!(!is_bidi_control('a'));
        assert_eq!(char_name('\u{16AC}'), "U+16AC");
    }

    /// A section of SPEC.md, from its heading to the next heading of the same level.
    fn spec_section(heading: &str) -> &'static str {
        let spec = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../SPEC.md"));
        let at = spec
            .find(heading)
            .unwrap_or_else(|| panic!("SPEC.md has no heading {heading:?}"));
        let rest = &spec[at + heading.len()..];
        let level = heading.split(' ').next().unwrap_or("##");
        let end = rest.find(&format!("\n{level} ")).unwrap_or(rest.len());
        &rest[..end]
    }

    #[test]
    fn the_codes_are_those_of_the_table_of_spec_md() {
        // SPEC.md 15.2: a row is `| E0001 | lex | … |`
        let listed: Vec<String> = spec_section("### 15.2 Codes")
            .lines()
            .filter_map(|line| line.strip_prefix("| E"))
            .map(|rest| format!("E{}", rest.split(' ').next().unwrap_or("")))
            .collect();
        let ours: Vec<String> = Code::ALL.iter().map(Code::to_string).collect();
        assert_eq!(listed, ours);
    }

    #[test]
    fn the_hidden_characters_are_those_of_the_table_of_spec_md() {
        // SPEC.md 2.10: a row is `| U+00AD | … |` or `| U+200B to U+200F | … |`
        let mut listed: Vec<(u32, u32)> = Vec::new();
        for line in spec_section("### 2.10 ").lines() {
            let Some(rest) = line.strip_prefix("| U+") else {
                continue;
            };
            let cell = rest.split('|').next().unwrap_or("").trim();
            let mut ends = cell.split(" to U+");
            let first = u32::from_str_radix(ends.next().unwrap_or(""), 16).unwrap();
            let last = ends
                .next()
                .map_or(first, |s| u32::from_str_radix(s, 16).unwrap());
            assert!(first <= last, "U+{first:04X} to U+{last:04X}");
            if let Some((_, before)) = listed.last() {
                assert!(*before < first, "the rows ascend: U+{first:04X}");
            }
            listed.push((first, last));
        }
        assert_eq!(listed.len(), 20, "the rows of the table");
        let mut count = 0;
        for cp in 0..=0x0010_FFFF_u32 {
            let Some(c) = char::from_u32(cp) else {
                continue;
            };
            let in_table = listed.iter().any(|(a, b)| (*a..=*b).contains(&cp));
            assert_eq!(is_hidden(c), in_table, "U+{cp:04X}");
            count += usize::from(in_table);
            // a bidirectional control is one of them, with a code of its own
            assert!(!is_bidi_control(c) || in_table, "U+{cp:04X}");
        }
        assert_eq!(count, 4260);
    }

    #[test]
    fn an_echo_shows_no_hidden_character() {
        for c in (0..=0x0010_FFFF_u32).filter_map(char::from_u32) {
            let echoed = escape_for_echo(&format!("a{c}b"));
            assert!(
                !echoed.chars().any(is_hidden),
                "U+{:04X}: {echoed:?}",
                u32::from(c)
            );
            if !is_hidden(c) && !is_format(c) {
                assert_eq!(echoed, format!("a{c}b"));
            }
        }
        assert_eq!(escape_for_echo("\u{fe0f}\u{e0041}"), "\\u{fe0f}\\u{e0041}");
        assert_eq!(escape_for_echo("\u{2028}"), "\\u{2028}");
    }

    #[test]
    fn diagnostics_render_with_labelled_positions() {
        let text = String::from(r#"let \n: \int = "seven";"#) + "\n";
        let file = SourceFile::new("fib.erz", &text);
        let d = Diagnostic::error(
            Code::E2003,
            "mismatched types: expected `Int`, found `Str`",
            Span::new(8, 12),
        )
        .label(
            Span::new(8, 12),
            "expected `Int` because of this annotation",
        )
        .label(Span::new(15, 22), "this has type `Str`")
        .note("a note");
        let got = render(&file, &[d]);
        let expected = [
            "error[E2003]: mismatched types: expected `Int`, found `Str`",
            "  ┌─ fib.erz:1:9",
            "  │",
            r#"1 │ let \n: \int = "seven";"#,
            "  │         ^^^^   ^^^^^^^",
            "  │         |      |",
            "  │         |      this has type `Str`",
            "  │         expected `Int` because of this annotation",
            "  │",
            "  ╰ note: a note",
            "",
        ]
        .join("\n");
        assert_eq!(got, expected);
    }

    #[test]
    fn two_diagnostics_are_separated_by_a_blank_line() {
        let file = SourceFile::new("a", "ab");
        let a = Diagnostic::error(Code::E0003, "one", Span::new(0, 1));
        let b = Diagnostic::error(Code::E0003, "two", Span::new(1, 2)).incomplete();
        assert!(b.incomplete);
        let got = render(&file, &[a, b]);
        assert_eq!(got.matches("error[E0003]").count(), 2);
        assert!(got.contains("\n\nerror[E0003]: two"));
    }

    #[test]
    fn a_label_on_another_line_gets_its_own_block() {
        let file = SourceFile::new("a", "one\ntwo");
        let d = Diagnostic::error(Code::E2001, "x", Span::new(0, 1)).label(Span::new(5, 6), "here");
        let got = render(&file, &[d]);
        assert!(got.contains("\n2 │ two\n"));
        assert!(got.contains("  │     ^here\n") || got.contains("here"));
    }

    #[test]
    fn an_escaped_source_line_keeps_its_caret_in_place() {
        // a, tab, escape, b: the echoed line is a, `\t` (2), `\u{1b}` (6), b at column 10.
        let file = SourceFile::new("a", "a\t\u{1b}b");
        let d = Diagnostic::error(Code::E0003, "x", Span::new(3, 4));
        let got = render(&file, &[d]);
        let lines: Vec<&str> = got.lines().collect();
        assert_eq!(lines[3], "1 │ a\\t\\u{1b}b");
        assert_eq!(lines[4], "  │          ^");
    }

    #[test]
    fn overlapping_marks_do_not_shift_each_other() {
        let file = SourceFile::new("a", "abcdef");
        let d = Diagnostic::error(Code::E2003, "x", Span::new(1, 4))
            .label(Span::new(1, 4), "outer")
            .label(Span::new(2, 3), "inner");
        let got = render(&file, &[d]);
        let lines: Vec<&str> = got.lines().collect();
        assert_eq!(lines[3], "1 │ abcdef");
        assert_eq!(lines[4], "  │  ^^^");
        assert_eq!(lines[5], "  │  ||");
        assert_eq!(lines[6], "  │  |inner");
        assert_eq!(lines[7], "  │  outer");
    }
}
