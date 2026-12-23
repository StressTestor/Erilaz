//! Every program of `examples/`: what it prints, how it ends, and that its two spellings
//! are one program.

mod common;

use common::{erilaz_in, root};
use std::path::PathBuf;

fn examples() -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = std::fs::read_dir(root().join("examples"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".erz"))
        .filter(|p| !p.to_string_lossy().ends_with(".ascii.erz"))
        .collect();
    list.sort();
    assert!(list.len() >= 8);
    list
}

/// The flags and the arguments `examples/MANIFEST` gives a program.
fn arguments(name: &str) -> (Vec<String>, Vec<String>) {
    let manifest = std::fs::read_to_string(root().join("examples/MANIFEST")).unwrap();
    let line = manifest
        .lines()
        .find(|l| l.split(' ').next() == Some(name))
        .unwrap_or("");
    line.split(' ')
        .skip(1)
        .map(String::from)
        .partition(|a| a.starts_with("--"))
}

#[test]
fn each_prints_what_is_expected_in_both_spellings() {
    for path in examples() {
        let name = path.file_name().unwrap().to_str().unwrap();
        let expected = |ext: &str| std::fs::read_to_string(path.with_extension(ext)).ok();
        let (flags, args) = arguments(name);
        for (file, runes) in [
            (name.to_string(), true),
            (name.replace(".erz", ".ascii.erz"), false),
        ] {
            let file = format!("examples/{file}");
            let mut line = vec!["run"];
            line.extend(flags.iter().map(String::as_str));
            line.push(&file);
            line.extend(args.iter().map(String::as_str));
            let ran = erilaz_in(&root(), &line, b"");
            assert_eq!(Some(ran.out), expected("out"), "{file}");
            let status = expected("status").map_or(0, |s| s.trim().parse().unwrap());
            assert_eq!(ran.code, Some(status), "{file}");
            // The diagnostic echoes the source, so its text belongs to one spelling.
            let want = expected("err").unwrap_or_default();
            if runes {
                assert_eq!(ran.err, want, "{file}");
            } else {
                assert_eq!(ran.err.lines().next(), want.lines().next(), "{file}");
            }
        }
    }
}

#[test]
fn same_ast() {
    for path in examples() {
        let ascii = path.with_extension("ascii.erz");
        let parse = |p: &PathBuf| erilaz_syntax::parse_source(&std::fs::read(p).unwrap()).unwrap();
        assert!(parse(&path) == parse(&ascii), "{}", path.display());
    }
}

#[test]
fn each_is_in_its_canonical_form() {
    for path in examples() {
        let name = path.to_str().unwrap().to_string();
        let ascii = name.replace(".erz", ".ascii.erz");
        let ran = erilaz_in(&root(), &["fmt", "--check", &name], b"");
        assert_eq!((ran.code, ran.out.as_str()), (Some(0), ""));
        let ran = erilaz_in(&root(), &["fmt", "--check", "--ascii", &ascii], b"");
        assert_eq!((ran.code, ran.out.as_str()), (Some(0), ""));
        assert!(std::fs::read_to_string(&ascii).unwrap().lines().count() > 1);
    }
}
