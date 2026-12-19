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
//! The syntax tree and the hand-written recursive descent parser.
//!
//! The grammar is `SPEC.md` section 4. A node carries an id and no position; the byte
//! spans of all nodes live in one table beside the tree, so two trees that differ only
//! in where their nodes were written compare equal. That is what the test of the rune
//! form and the ASCII twin of an example relies on.
//!
//! The entry points that take source, [`parse_source`] and [`parse_chunk_source`], run
//! on the thread with the stack of the host (`erilaz_core::host`), so that a source at
//! the nesting limit is E1002 and never a stack overflow. The others need that stack.

pub mod ast;
pub mod parser;

pub use ast::{Chunk, Expr, ExprKind, NodeId, Stmt};
pub use parser::{
    lex_and_parse, lex_and_parse_chunk, parse, parse_chunk, parse_chunk_source, parse_source,
};
