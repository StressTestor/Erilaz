//! `--max-steps` and `--max-memory` (SPEC 13.1), and the size limits of section 14.

mod common;

use common::{fails, script};

#[test]
fn a_run_ends_when_its_steps_are_used() {
    let forever = "raido { }";
    fails(&["--max-steps=1000"], forever, 3, "E3009");
    fails(&["--max-steps=1000"], "raido tiwaz { }", 3, "E3009");
    let recursive = "fehu \\ff(\\nn: \\int) -> \\int { \\ff(\\nn) }\n\\ff(1);";
    fails(&["--max-steps=100"], recursive, 3, "E3009");
}

#[test]
fn the_steps_are_exact() {
    // The call, the addition, and its two operands inside `\str`: 5 evaluations.
    let source = "\\println(\\str(1 + 2));";
    let ran = script(&["--max-steps=5"], source);
    assert_eq!(
        (ran.code, ran.out.as_str()),
        (Some(0), "3\n"),
        "{}",
        ran.err
    );
    fails(&["--max-steps=4"], source, 3, "E3009");
}

#[test]
fn a_run_ends_when_its_values_hold_too_much() {
    for grow in [
        "laukaz uruz \\ss = \"x\"; raido { \\ss = \\ss + \\ss; }",
        "laukaz uruz \\xs = [1]; raido { \\xs.\\push(1); }",
        "laukaz uruz \\mm = {1: 1}; raido { \\mm[\\mm.\\length() + 1] = 1; }",
        "laukaz uruz \\bb = \\to_bytes(\"x\"); raido { \\bb = \\bb + \\bb; }",
        "laukaz uruz \\jj = \\json_parse(\"[1]\").\\unwrap(); raido { \\jj = \\to_json([\\jj, \\jj, \\jj]); }",
    ] {
        fails(&["--max-memory=5000"], grow, 3, "E3010");
    }
    // What is dropped does not count.
    let steady = "raido \\nn ingwaz \\range(100) { laukaz \\xs = \\range(100); }";
    assert_eq!(script(&["--max-memory=5000"], steady).code, Some(0));
}

#[test]
fn a_budget_is_a_number_from_one_up() {
    for bad in [
        "--max-steps=0",
        "--max-steps",
        "--max-steps=-1",
        "--max-memory=1k",
        "--max-memory=+5",
    ] {
        assert_eq!(script(&[bad], "").code, Some(1), "{bad}");
    }
}

#[test]
fn a_value_has_a_largest_size_without_a_budget() {
    for source in [
        "laukaz uruz \\ss = \"0123456789abcdef\"; raido { \\ss = \\ss + \\ss; }",
        "\\range(4000001);",
        "laukaz \\aa = \"aaaaaaaaaaaaaaaa\"; laukaz uruz \\ss = \\aa; raido { \\ss = \\ss.\\rewrite(\"a\", \\aa); }",
        "laukaz uruz \\xs = \\range(1000000); raido { \\xs = \\xs + \\xs; }",
    ] {
        fails(&[], source, 3, "E3006");
    }
}
