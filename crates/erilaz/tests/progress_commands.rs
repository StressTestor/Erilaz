//! `PROGRESS.md` lists every item of the definition of done with the command that proves
//! it, and each command names a test that exists (GOAL 9.10).

mod common;

use common::root;

#[test]
fn every_item_has_a_command_that_exists() {
    let read = |name: &str| std::fs::read_to_string(root().join(name)).unwrap();
    let progress = read("PROGRESS.md");
    let table = progress
        .split("## Evidence for GOAL.md section 9")
        .nth(1)
        .and_then(|t| t.split("\n## ").next())
        .unwrap();
    let goal = read("GOAL.md");
    let done = goal
        .split("\n## 9. Definition of done")
        .nth(1)
        .and_then(|t| t.split("\n## ").next())
        .unwrap();
    let items = (1..)
        .take_while(|n| done.contains(&format!("\n{n}. ")))
        .count();
    assert!(items >= 11);
    let verify = read("scripts/verify.sh");
    for n in 1..=items {
        let row = table
            .lines()
            .find(|l| l.starts_with(&format!("| {n} |")))
            .unwrap_or_else(|| panic!("item {n} is not listed"));
        assert!(
            row.contains("`cargo ") || row.contains("`scripts/verify.sh`"),
            "item {n}"
        );
        for part in row.split("--test ").skip(1) {
            let test: String = part
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            let found = std::fs::read_dir(root().join("crates"))
                .unwrap()
                .any(|c| c.unwrap().path().join(format!("tests/{test}.rs")).exists());
            assert!(
                found,
                "item {n} names the test {test}, which does not exist"
            );
        }
    }
    assert!(verify.contains("cargo test"));
}
