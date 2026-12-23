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
//! The interpreter: it walks a checked program and runs it.
//!
//! It needs the stack of the host (`erilaz_core::host`). Every limit it enforces is an
//! Erilaz limit that is reached before that stack is.

mod builtins;
pub mod digest;
mod display;
pub mod encode;
mod interp;
pub mod json;
mod sort;
mod typed_json;
pub mod value;

pub use display::{printable, quote};
pub use interp::{Budget, Failure, Interp, Io, Stop};
pub use value::Value;
