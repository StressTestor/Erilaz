//! The layout of a formatted file: what the formatter promises about its lines.
//!
//! * The file ends with exactly one line break, and has no tab.
//! * No line ends with a space, and every line starts at a multiple of the indent.
//! * No line is longer than the width, counted in its rune form as the formatter counts
//!   it. Four things may make a line longer, and nothing else may:
//!   * a comment that ends the line, or after which nothing but closing brackets, commas
//!     and `;` follow: it takes no room, since it can be neither moved nor broken, and
//!     a closer never stands below it alone;
//!   * a token which would not fit on the line even at its start, in the indentation of
//!     the line: the formatter breaks lines between tokens, never inside one, and takes
//!     every break before a token before it lets a line run past the width;
//!   * the lines a string or a comment runs over: what is written there is the source;
//!   * the operator at the end of a line of a chain: it takes its operand to the next
//!     line, and stands past the width to do so, by its own width and one space.

use erilaz_core::limits::{FMT_INDENT, FMT_MAX_WIDTH};
use erilaz_lexer::{TokenKind, lex};

/// One token or comment of a line: where it begins in the text, how many columns it
/// takes, how many characters that is more than its columns, and whether it is an
/// operator of a chain.
struct Piece {
    at: usize,
    cols: usize,
    extra: usize,
    /// An operator of a chain.
    operator: bool,
}

/// The first line of `text` that breaks a promise, and how; `None` when all are kept.
/// The text must be a file that lexes: one the formatter wrote, or checked to be so.
pub fn first_flaw(text: &str) -> Option<String> {
    if !text.ends_with('\n') || text.ends_with("\n\n") {
        return Some("the file does not end with exactly one line break".to_string());
    }
    if text.contains('\t') {
        return Some("a tab is written".to_string());
    }
    let tokens = lex(text.as_bytes()).ok()?;
    let lines: Vec<&str> = text.split('\n').collect();
    // the first byte of every line
    let starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let line_of = |at: usize| starts.partition_point(|start| *start <= at) - 1;
    let mut pieces: Vec<Vec<Piece>> = (0..lines.len()).map(|_| Vec::new()).collect();
    // the lines a string or a comment that runs over several lines touches
    let mut verbatim = vec![false; lines.len()];
    // the comments in one line: the line, and where they begin and end
    let mut comments: Vec<(usize, usize, usize)> = Vec::new();
    for token in &tokens {
        let mut spans: Vec<(usize, usize, Option<&TokenKind>)> = token
            .lead
            .iter()
            .map(|c| (c.span.start as usize, c.span.end as usize, None))
            .collect();
        spans.push((
            token.span.start as usize,
            token.span.end as usize,
            Some(&token.kind),
        ));
        for (at, end, kind) in spans {
            let first = line_of(at);
            let last = line_of(end.saturating_sub(1).max(at));
            if first != last {
                // the lines from where it begins to where it ends
                let up_to = last.min(lines.len().saturating_sub(1));
                for mark in verbatim.iter_mut().take(up_to + 1).skip(first) {
                    *mark = true;
                }
                continue;
            }
            let chars = text.get(at..end).unwrap_or("").chars().count();
            let cols = match kind {
                None => chars,
                Some(TokenKind::Ident(name)) => name.chars().count(),
                Some(TokenKind::Keyword(_)) => 1,
                Some(_) => chars,
            };
            let operator = matches!(
                kind,
                Some(
                    TokenKind::OrOr
                        | TokenKind::AndAnd
                        | TokenKind::EqEq
                        | TokenKind::NotEq
                        | TokenKind::Lt
                        | TokenKind::Le
                        | TokenKind::Gt
                        | TokenKind::Ge
                        | TokenKind::Plus
                        | TokenKind::Minus
                        | TokenKind::Star
                        | TokenKind::Slash
                        | TokenKind::Percent
                )
            );
            if let Some(line) = pieces.get_mut(first) {
                line.push(Piece {
                    at,
                    cols,
                    extra: chars - cols,
                    operator,
                });
            }
            if kind.is_none() {
                comments.push((first, at, end));
            }
        }
    }

    for (i, line) in lines.iter().enumerate() {
        if i + 1 == lines.len() {
            // what is after the last line break: nothing
            continue;
        }
        if verbatim.get(i).copied().unwrap_or(true) {
            continue;
        }
        let number = i + 1;
        if line.trim_end() != *line {
            return Some(format!("line {number} ends with a space: {line:?}"));
        }
        if line.is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start_matches(' ').len();
        if indent % FMT_INDENT != 0 {
            return Some(format!("line {number} starts at column {indent}: {line:?}"));
        }

        let line_at = starts[i];
        let mut on_line: Vec<&Piece> = pieces[i].iter().collect();
        on_line.sort_by_key(|piece| piece.at);
        // a comment with nothing after it on the line but closers ends the line, and
        // takes no room: the line is measured up to where it begins
        let ending = comments
            .iter()
            .filter(|(on, at, end)| {
                *on == i
                    && at < end
                    && line.get(end - line_at..).is_some_and(|rest| {
                        rest.trim()
                            .chars()
                            .all(|c| matches!(c, ')' | ']' | '}' | ',' | ';'))
                    })
            })
            .map(|(_, at, _)| *at)
            .max();
        let cut = ending.unwrap_or(line_at + line.len());
        // how many characters before `limit` are not columns
        let extra_before = |limit: usize| -> usize {
            on_line
                .iter()
                .filter(|piece| piece.at < limit)
                .map(|piece| piece.extra)
                .sum()
        };
        // without the spaces before a comment that ends the line
        let measured = line
            .get(..cut - line_at)
            .map_or(0, |part| part.trim_end().chars().count());
        let cols = measured.saturating_sub(extra_before(cut));
        let code: Vec<&Piece> = on_line
            .iter()
            .copied()
            .filter(|piece| piece.at < cut)
            .collect();
        // the operator at the end of the line, with the space before it
        let overhang = code
            .last()
            .filter(|piece| piece.operator)
            .map_or(0, |piece| piece.cols + 1);
        if cols <= FMT_MAX_WIDTH + overhang {
            continue;
        }
        // longer than the width: a token on the line must be too long for a line of
        // this indentation, by itself
        let wide = code.iter().any(|piece| indent + piece.cols > FMT_MAX_WIDTH);
        if !wide {
            return Some(format!("line {number} is {cols} columns long:\n{line}"));
        }
    }
    None
}
