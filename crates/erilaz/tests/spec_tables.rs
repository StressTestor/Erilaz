//! `SPEC.md` says what the implementation does: every table marked normative is held to
//! the code, and every program in it is one.

mod common;

use common::{Dir, root};
use erilaz_checker::Builtin;
use erilaz_checker::tables::Grant;
use erilaz_core::limits::{LIMITS, grouped};
use erilaz_core::runes::{ELDER, YOUNGER, keys_to_runes};

fn spec() -> String {
    std::fs::read_to_string(root().join("SPEC.md")).unwrap()
}

/// The text from one heading to the next of the same depth.
fn section(text: &str, heading: &str) -> String {
    let start = text
        .find(&format!("\n{heading}"))
        .unwrap_or_else(|| panic!("{heading}"));
    let depth = heading.split(' ').next().unwrap();
    let rest = &text[start + 1..];
    let end = rest[1..]
        .find(&format!("\n{depth} "))
        .map_or(rest.len(), |i| i + 1);
    rest[..end].to_string()
}

/// The cells of every row of the tables in a text. A `|` inside code is no border when it
/// is written as the tables of the spec write it, inside backticks.
fn rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("|--"))
        .map(|l| {
            let mut cells = vec![String::new()];
            let mut code = false;
            for c in l.trim_matches('|').chars() {
                match c {
                    '`' => {
                        code = !code;
                        cells.last_mut().unwrap().push(c);
                    }
                    '|' if !code => cells.push(String::new()),
                    c => cells.last_mut().unwrap().push(c),
                }
            }
            cells.iter().map(|c| c.trim().to_string()).collect()
        })
        .collect()
}

#[test]
fn the_alphabet_and_the_keywords() {
    let table = rows(&section(&spec(), "## 3. Token table"));
    let elder: Vec<&Vec<String>> = table
        .iter()
        .filter(|r| r.len() == 6 && r[0] != "Rune")
        .collect();
    assert_eq!(elder.len(), ELDER.len());
    for (row, rune) in elder.iter().zip(ELDER) {
        assert_eq!(row[0], rune.ch.to_string());
        assert_eq!(row[1], format!("U+{:04X}", u32::from(rune.ch)));
        assert_eq!(row[2], format!("`{}`", rune.alias));
        assert_eq!(row[3], format!("`{}`", rune.key));
        assert_eq!(
            row[4],
            rune.kw.map_or("—".into(), |k| format!("`{}`", k.name()))
        );
        assert_eq!(row[5] == "reserved", rune.kw.is_none(), "{row:?}");
    }
    let younger: Vec<&Vec<String>> = table
        .iter()
        .filter(|r| r.len() == 3 && r[0] != "Value")
        .collect();
    assert_eq!(younger.len(), 16);
    for (value, (row, rune)) in younger.iter().zip(YOUNGER).enumerate() {
        assert_eq!(row[0], format!("{value:X}"));
        assert_eq!(row[1], rune.to_string());
        assert_eq!(row[2], format!("U+{:04X}", u32::from(rune)));
    }
}

#[test]
fn the_standard_library() {
    let text = section(&spec(), "## 11. Standard library");
    let table: Vec<Vec<String>> = rows(&text)
        .into_iter()
        .filter(|r| r[0].starts_with("`\\"))
        .collect();
    assert_eq!(table.len(), Builtin::ALL.len());
    for (row, b) in table.iter().zip(Builtin::ALL) {
        assert_eq!(row[0], format!("`\\{}`", b.keys()));
        assert_eq!(row[1], b.name());
        assert_eq!(Some(row[1].clone()), keys_to_runes(b.keys()));
        assert_eq!(row[2], format!("`{}`", b.signature()));
        let grant = match b.grant() {
            Grant::None => "none",
            Grant::Read => "read",
            Grant::Write => "write",
            Grant::Env => "env",
            Grant::Mutates => "`uruz`",
            Grant::Json => "json",
        };
        assert_eq!(row[3], grant, "{}", b.keys());
    }
}

#[test]
fn the_limits() {
    let table = rows(&section(&spec(), "## 14. Limits"));
    let table: Vec<&Vec<String>> = table.iter().filter(|r| r[0].starts_with('`')).collect();
    assert_eq!(table.len(), LIMITS.len());
    for (row, (name, value)) in table.iter().zip(LIMITS) {
        assert_eq!(row[0], format!("`{name}`"));
        assert_eq!(row[1], grouped(*value), "{name}");
    }
}

#[test]
fn the_flags_and_the_commands() {
    let text = spec();
    for flag in [
        "--allow-read",
        "--allow-write",
        "--allow-env",
        "--max-steps",
        "--max-memory",
        "--check",
        "--ascii",
        "--grants",
    ] {
        assert!(
            text.contains(flag) && erilaz::cli::HELP.contains(flag),
            "{flag}"
        );
    }
    let dir = Dir::new();
    let help = common::erilaz_in(&dir.0, &["repl"], b":help\n").out;
    for row in rows(&section(&text, "## 17. REPL"))
        .iter()
        .filter(|r| r[0].starts_with("`:"))
    {
        let name = row[0].trim_matches('`').split([' ', '`']).next().unwrap();
        assert!(help.contains(name), "{name}");
    }
}

/// Every keyword has a program that uses it as its row says.
#[test]
fn every_keyword_does_what_its_row_says() {
    let out = common::prints(
        "fehu \\ff(\\nn: \\int) -> \\int { gebo \\nn; }\n\
         sowilo \\box { \\aa: \\int }\n\
         ansuz \\way { \\up, \\down }\n\
         laukaz uruz \\ss = 0;\n\
         raido \\ii ingwaz \\range(5) {\n\
           isaz \\ii == 1 { kauna; } ehwaz { isaz \\ii == 4 { berkanan; } }\n\
           \\ss = \\ss + \\ff(\\ii);\n\
         }\n\
         mannaz \\up { \\up => \\println(\\str([tiwaz, naudiz])), \\down => (), }\n\
         \\println(\\str(\\ss + \\box(1).\\aa));\n",
    );
    assert_eq!(out, "[ᛏ, ᚾ]\n6\n");
}
