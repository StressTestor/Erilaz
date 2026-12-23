//! `README.md` shows programs and what they print. Both are true.

mod common;

use common::{Dir, erilaz_in, prints, root};
use erilaz_core::runes::ELDER;

fn readme() -> String {
    std::fs::read_to_string(root().join("README.md")).unwrap()
}

/// The fenced blocks of a text: language and content.
fn blocks(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if let Some(language) = line.strip_prefix("```") {
            let body: Vec<&str> = lines.by_ref().take_while(|l| *l != "```").collect();
            out.push((language.to_string(), body.join("\n") + "\n"));
        }
    }
    out
}

#[test]
fn every_program_prints_what_stands_below_it() {
    let blocks = blocks(&readme());
    let mut count = 0;
    for pair in blocks.windows(2) {
        if pair[0].0 == "erz" {
            assert_eq!(pair[1].0, "text", "a program without its output");
            assert_eq!(prints(&pair[0].1), pair[1].1, "{}", pair[0].1);
            count += 1;
        }
    }
    assert!(count >= 6);
}

#[test]
fn the_first_two_programs_are_one() {
    let blocks = blocks(&readme());
    let mut programs = blocks.iter().filter(|(l, _)| l == "erz").map(|(_, p)| p);
    let mut parse = || erilaz_syntax::parse_source(programs.next().unwrap().as_bytes()).unwrap();
    assert!(parse() == parse());
}

#[test]
fn the_list_of_grants_is_the_one_the_command_prints() {
    let (_, session) = blocks(&readme())
        .into_iter()
        .find(|(l, _)| l == "console")
        .unwrap();
    let mut lines = session.lines();
    let command = lines.next().unwrap().strip_prefix("$ erilaz ").unwrap();
    let args: Vec<&str> = command.split(' ').collect();
    let shown: Vec<&str> = lines.take_while(|l| !l.is_empty()).collect();
    let ran = erilaz_in(&root(), &args, b"");
    assert_eq!(ran.out.lines().collect::<Vec<&str>>(), shown);
}

#[test]
fn the_alphabet_is_whole() {
    let text = readme();
    for rune in ELDER {
        let row = format!("| {} | `{}` | `{}` |", rune.ch, rune.key, rune.alias);
        assert!(text.contains(&row), "{row}");
    }
}

#[test]
fn what_it_points_to_exists() {
    let text = readme();
    for part in text.split("](").skip(1) {
        let target = part.split(')').next().unwrap();
        if !target.starts_with("http") {
            let file = target.split('#').next().unwrap();
            assert!(root().join(file).exists(), "{target}");
        }
    }
    assert!(root().join("docs/assets/demo.gif").exists());
    assert!(Dir::new().run(&["help"]).out.contains("--allow-read"));
}
