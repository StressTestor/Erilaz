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
//! The type checker.
//!
//! [`check`] takes a syntax tree and gives either diagnostics or a [`ir::Program`]: the
//! same program with every name resolved to a slot, a global, a function or a built-in,
//! and with the few types the interpreter needs at run time. A program that has a
//! diagnostic has no `Program`, so there is nothing the interpreter could run.
//!
//! What a session knows is a [`Session`]. A script has a fresh one; the REPL keeps one,
//! and an entry that fails leaves it as it was.
//!
//! The checker walks the tree by recursion and needs the stack of the host
//! (`erilaz_core::host`).

mod check;
mod defs;
pub mod infer;
pub mod ir;
pub mod tables;
pub mod types;
mod useful;

pub use check::{Session, check};
pub use tables::Builtin;
pub use types::{Shape, Type, TypeDef};
