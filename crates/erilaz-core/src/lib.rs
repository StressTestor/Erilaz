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
//! The core of Erilaz: the alphabet, the keyword table, every limit, spans and
//! diagnostics. Every other crate depends on this one and on nothing else below it.

pub mod diag;
pub mod host;
pub mod limits;
pub mod rng;
pub mod runes;
pub mod span;

pub use diag::{Code, Diagnostic, Label, escape_for_echo};
pub use host::{HostFailure, with_host_stack};
pub use rng::Rng;
pub use runes::{Keyword, Rune, Style};
pub use span::{Pos, SourceFile, Span};
