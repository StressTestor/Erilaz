#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented,
        clippy::indexing_slicing,
        clippy::arithmetic_side_effects,
        clippy::string_slice
    )
)]
//! The formatter.
//!
//! The formatter walks the syntax tree in step with the tokens (`printer.rs`) and builds a
//! document (`doc.rs`), which is rendered to lines.
//!
//! * The canonical form is runes: keyword aliases and `\` escapes are written as runes.
//!   With `ascii` set, the ASCII form is written instead.
//! * A string, a comment and the digits of a literal are written from the source, byte
//!   for byte. They are never taken from the tree, which does not keep their bytes.
//! * A line is measured in the rune form in both modes. The layout is the same in both,
//!   so formatting the ASCII form again as runes gives the canonical file.
//! * Parentheses that the tree does not need are dropped, and the ones an expression
//!   needs to keep its meaning are added.
//!
//! Formatting never changes what a program means: the output parses to the same tree as
//! the input, and formatting an already formatted file gives the same text.

mod doc;
mod printer;

use erilaz_core::Style;
use erilaz_core::diag::Diagnostic;
use erilaz_core::host::with_host_stack;
use erilaz_core::limits::{FMT_INDENT, FMT_MAX_WIDTH};
use erilaz_lexer::{Token, lex};
use erilaz_syntax::{Chunk, parse};

/// Format a file, on the thread with the stack of the host: the walk of the tree and the
/// rendering of the document recurse as deep as the tree is.
///
/// A file that does not lex or parse is the lexer's or the parser's diagnostic.
pub fn format_source(src: &[u8], ascii: bool) -> Result<String, Diagnostic> {
    with_host_stack(|| format_on_this_stack(src, ascii))
        .unwrap_or_else(|failure| Err(failure.diagnostic()))
}

/// Format a file on the stack of the caller, for a driver that already runs inside
/// [`with_host_stack`].
pub fn format_on_this_stack(src: &[u8], ascii: bool) -> Result<String, Diagnostic> {
    let tokens = lex(src)?;
    let chunk = parse(&tokens)?;
    format_chunk(src, &chunk, &tokens, ascii)
}

/// Format a file from what the lexer and the parser made of it. `tokens` is the lexer's
/// output for `src` and `chunk` the parser's output for `tokens`; the formatter checks
/// at every token that they agree, and answers E6001 if they do not.
///
/// Needs the stack of the host for a tree near the nesting limit, like the parser.
pub fn format_chunk(
    src: &[u8],
    chunk: &Chunk,
    tokens: &[Token],
    ascii: bool,
) -> Result<String, Diagnostic> {
    printer::print(
        src,
        chunk,
        tokens,
        if ascii { Style::Ascii } else { Style::Rune },
    )
}
