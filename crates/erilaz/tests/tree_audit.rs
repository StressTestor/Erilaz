//! What must not be in the tree (GOAL 9.8): no unsafe code, nothing left to do, no rune
//! outside the one table, no dependency, and no file or environment access outside the
//! one crate that checks grants.

mod common;

use std::path::{Path, PathBuf};

use common::root;

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn all() -> Vec<(String, String)> {
    let mut files = Vec::new();
    sources(&root().join("crates"), &mut files);
    files
        .into_iter()
        .map(|p| {
            let name = p
                .strip_prefix(root())
                .unwrap()
                .to_str()
                .unwrap()
                .to_string();
            (name, std::fs::read_to_string(p).unwrap())
        })
        .collect()
}

/// The code of a file, without its unit tests and without comments.
fn code(text: &str) -> String {
    text.split("\n#[cfg(test)]\nmod ")
        .next()
        .unwrap()
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<&str>>()
        .join("\n")
}

#[test]
fn every_crate_forbids_unsafe_code() {
    let mut roots = 0;
    for (name, text) in all() {
        if name.ends_with("/src/lib.rs") || name.ends_with("/src/main.rs") {
            assert!(text.starts_with("#![forbid(unsafe_code)]"), "{name}");
            roots += 1;
        }
    }
    let crates = std::fs::read_dir(root().join("crates")).unwrap().count();
    assert_eq!(
        roots,
        crates + 1,
        "a library for each crate, and one binary"
    );
}

#[test]
fn nothing_is_left_undone_and_no_test_is_skipped() {
    // Written in two parts, so that this file does not hold them itself.
    let words = [
        ["todo", "!("],
        ["unimple", "mented!("],
        ["#[ig", "nore"],
        ["uns", "afe {"],
        ["uns", "afe fn"],
    ];
    for (name, text) in all() {
        for word in &words {
            assert!(
                !text.contains(&word.concat()),
                "{name} has {}",
                word.concat()
            );
        }
    }
}

#[test]
fn a_rune_is_written_in_one_table_only() {
    for (name, text) in all() {
        if !name.contains("/src/") || name.ends_with("erilaz-core/src/runes.rs") {
            continue;
        }
        let found = code(&text)
            .chars()
            .find(|c| ('\u{16a0}'..='\u{16ff}').contains(c));
        assert_eq!(found, None, "{name}");
    }
}

#[test]
fn files_and_the_environment_are_touched_in_one_crate() {
    for (name, text) in all() {
        if !name.contains("/src/") || name.starts_with("crates/erilaz-capability/") {
            continue;
        }
        let code = code(&text);
        for word in [
            "std::fs",
            "std::net",
            "std::process::Command",
            " File::",
            "OpenOptions",
            "env::var",
            "TcpStream",
        ] {
            assert!(!code.contains(word), "{name} has {word}");
        }
    }
}

#[test]
fn there_is_no_dependency_outside_the_tree() {
    let lock = std::fs::read_to_string(root().join("Cargo.lock")).unwrap();
    assert!(!lock.contains("source ="), "Cargo.lock names a registry");
}
