//! Byte spans and source files.

use std::rc::Rc;

use crate::diag::escape_for_echo;

/// A half-open range of byte offsets in one source file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Span {
    /// First byte, included.
    pub start: u32,
    /// Last byte, excluded.
    pub end: u32,
}

impl Span {
    /// A span from `start` to `end`.
    pub fn new(start: usize, end: usize) -> Span {
        Span {
            start: u32::try_from(start).unwrap_or(u32::MAX),
            end: u32::try_from(end).unwrap_or(u32::MAX),
        }
    }

    /// A span that covers both.
    pub fn join(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    /// Its length in bytes.
    pub fn len(self) -> usize {
        usize::try_from(self.end.saturating_sub(self.start)).unwrap_or(usize::MAX)
    }

    /// Is it empty?
    pub fn is_empty(self) -> bool {
        self.end <= self.start
    }
}

/// A position in a source file: a line and a column, both counted from 1.
/// A column counts code points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    /// The line, from 1.
    pub line: usize,
    /// The column in code points, from 1.
    pub col: usize,
}

/// One source file and its line index.
#[derive(Debug)]
pub struct SourceFile {
    /// The name as it was given on the command line.
    pub name: Rc<str>,
    /// The text, valid UTF-8.
    pub text: Rc<str>,
    line_starts: Vec<u32>,
}

impl SourceFile {
    /// Index the lines of a text. LF, CRLF and a bare CR each end one line.
    pub fn new(name: &str, text: &str) -> Rc<SourceFile> {
        let mut line_starts = vec![0u32];
        for (i, c) in text.char_indices() {
            match c {
                '\n' => line_starts.push(next_offset(i)),
                // In CRLF the CR ends the line; the LF that follows starts none.
                '\r' if text.as_bytes().get(i.saturating_add(1)) != Some(&b'\n') => {
                    line_starts.push(next_offset(i));
                }
                _ => {}
            }
        }
        // A file that ends with a line ending has no empty line after it.
        let ends_with_break = text.ends_with(['\n', '\r']);
        if ends_with_break
            && line_starts.last() == Some(&u32::try_from(text.len()).unwrap_or(u32::MAX))
        {
            line_starts.pop();
        }
        Rc::new(SourceFile {
            name: Rc::from(name),
            text: Rc::from(text),
            line_starts,
        })
    }

    /// The number of lines. An empty file has one empty line.
    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// The byte offset where a line begins. Lines are counted from 1.
    pub fn line_start(&self, line: usize) -> usize {
        match line.checked_sub(1).and_then(|i| self.line_starts.get(i)) {
            Some(&s) => usize_of(s),
            None => self.text.len(),
        }
    }

    /// The text of a line, without its line ending. Lines are counted from 1.
    pub fn line_text(&self, line: usize) -> &str {
        let start = self.line_start(line);
        let end = self.line_start(line.saturating_add(1));
        let slice = self.text.get(start..end).unwrap_or("");
        slice.trim_end_matches(['\n', '\r'])
    }

    /// The line a byte offset is on. Lines are counted from 1.
    pub fn line_of(&self, offset: u32) -> usize {
        let offset = offset.min(u32::try_from(self.text.len()).unwrap_or(u32::MAX));
        self.line_starts.partition_point(|&s| s <= offset).max(1)
    }

    /// The line and column of a byte offset. A column counts code points from 1.
    pub fn pos(&self, offset: u32) -> Pos {
        let line = self.line_of(offset);
        let start = self.line_start(line);
        let col = self
            .text
            .get(start..usize_of(offset))
            .map(|prefix| prefix.chars().count())
            .unwrap_or(0);
        Pos {
            line,
            col: col.saturating_add(1),
        }
    }

    /// The column of a byte offset in the *escaped* rendering of its line, from 1.
    /// This is where a caret must be drawn to sit under the character.
    pub fn echo_col(&self, offset: u32) -> usize {
        let line = self.line_of(offset);
        let start = self.line_start(line);
        let col = self
            .text
            .get(start..usize_of(offset))
            .map(|prefix| escape_for_echo(prefix).chars().count())
            .unwrap_or(0);
        col.saturating_add(1)
    }
}

/// Widen a byte offset. Sources are far below `u32::MAX`, so this never loses a bit.
pub(crate) fn usize_of(offset: u32) -> usize {
    offset as usize
}

fn next_offset(i: usize) -> u32 {
    u32::try_from(i.saturating_add(1)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_join_and_measure() {
        let a = Span::new(2, 5);
        let b = Span::new(9, 4);
        assert_eq!(a.join(b), Span::new(2, 5));
        assert_eq!(a.len(), 3);
        assert!(!a.is_empty());
        assert!(Span::default().is_empty());
    }

    #[test]
    fn lines_are_indexed_for_lf_crlf_and_cr() {
        let f = SourceFile::new("a", "one\ntwo\r\nthree\rfour");
        assert_eq!(f.line_count(), 4);
        assert_eq!(f.line_text(1), "one");
        assert_eq!(f.line_text(2), "two");
        assert_eq!(f.line_text(3), "three");
        assert_eq!(f.line_text(4), "four");
        assert_eq!(f.pos(0), Pos { line: 1, col: 1 });
        assert_eq!(f.pos(3), Pos { line: 1, col: 4 });
        assert_eq!(f.pos(4), Pos { line: 2, col: 1 });
        assert_eq!(f.pos(8), Pos { line: 2, col: 5 });
        assert_eq!(f.pos(9), Pos { line: 3, col: 1 });
        assert_eq!(f.pos(10), Pos { line: 3, col: 2 });
        assert_eq!(f.line_text(99), "");
    }

    #[test]
    fn a_trailing_newline_adds_no_empty_line() {
        let f = SourceFile::new("a", "x\n");
        assert_eq!(f.line_count(), 1);
        let f = SourceFile::new("a", "x\n\n");
        assert_eq!(f.line_count(), 2);
        let f = SourceFile::new("a", "");
        assert_eq!(f.line_count(), 1);
        assert_eq!(f.pos(0), Pos { line: 1, col: 1 });
    }

    #[test]
    fn columns_count_code_points_and_escapes() {
        let f = SourceFile::new("a", "ab\u{1b}cd");
        assert_eq!(f.pos(3), Pos { line: 1, col: 4 });
        // "ab" is 2 columns and the escaped control character is 6.
        assert_eq!(f.echo_col(3), 2 + 6 + 1);
    }

    #[test]
    fn offsets_out_of_range_are_clamped() {
        let f = SourceFile::new("a", "ab");
        assert_eq!(f.line_of(99), 1);
        assert_eq!(f.line_start(99), 2);
    }
}
