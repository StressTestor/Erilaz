//! The REPL (SPEC 17), as a session of a user.

mod common;

use common::{Dir, Ran, erilaz_in};

fn session(flags: &[&str], input: &str) -> Ran {
    let mut args = vec!["repl"];
    args.extend(flags);
    erilaz_in(&Dir::new().0, &args, input.as_bytes())
}

/// What is printed after the first line, without the prompts.
fn says(input: &str) -> String {
    let ran = session(&[], input);
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert_eq!(ran.err, "", "{input}");
    let (_, rest) = ran.out.split_once('\n').unwrap();
    rest.replace("erilaz> ", "")
        .replace("   ...> ", "")
        .trim_end()
        .to_string()
}

#[test]
fn values_and_types_are_printed_and_bindings_stay() {
    assert_eq!(
        says("ᛚ ᚦᚦ = 20;\nᚦᚦ + 1\n[\"a\"]\n"),
        "ᚦᚦ: ᛁᚾᛏ = 20\n21 : ᛁᚾᛏ\n[\"a\"] : ᛚᛁᛊᛏ<ᛊᛏᚱ>"
    );
}

#[test]
fn ascii_input_is_echoed_in_runes() {
    assert_eq!(says("laukaz \\xx = 1;\n"), "ᛚ ᚦᚦ = 1;\nᚦᚦ: ᛁᚾᛏ = 1");
    assert_eq!(says("1 + 1\n"), "2 : ᛁᚾᛏ");
}

#[test]
fn an_entry_goes_on_until_it_is_complete() {
    let ran = session(&[], "ᚠ ᚠᚠ(ᚾᚾ: ᛁᚾᛏ) -> ᛁᚾᛏ {\nᚾᚾ * 2\n}\nᚠᚠ(21)\n");
    assert_eq!(ran.out.matches("   ...> ").count(), 2, "{}", ran.out);
    assert!(ran.out.contains("42 : ᛁᚾᛏ"));
    // What can never be completed is an error at once.
    let ran = session(&[], "\"open\n1\n");
    assert!(ran.err.starts_with("error[E0012]"));
    assert!(ran.out.contains("1 : ᛁᚾᛏ"));
}

#[test]
fn an_entry_that_fails_changes_no_binding() {
    let ran = session(
        &[],
        "ᛚ ᚦᚦ = 1;\nᛚ ᚦᚦ = 1 / 0;\nᛚ ᚦᚦ = \"a\" + 1;\nᚦᚦ\nᛚ ᛇᛇ = [ᚦᚦ][5];\nᛇᛇ\n",
    );
    assert!(ran.out.contains("1 : ᛁᚾᛏ"), "{}", ran.out);
    for code in ["E3002", "E2003", "E3003", "E2001"] {
        assert!(ran.err.contains(code), "{code}\n{}", ran.err);
    }
    assert_eq!(ran.code, Some(0));
}

#[test]
fn an_entry_can_redefine_a_name_for_later_entries() {
    assert_eq!(
        says(
            "ᚠ ᚠᚠ() -> ᛁᚾᛏ { 1 }\nᚠ ᚷᚷ() -> ᛁᚾᛏ { ᚠᚠ() }\nᚠ ᚠᚠ() -> ᛊᛏᚱ { \"two\" }\nᚷᚷ()\nᚠᚠ()\nᛚ ᚠᚠ = 3;\nᚠᚠ\n"
        ),
        "1 : ᛁᚾᛏ\ntwo : ᛊᛏᚱ\nᚠᚠ: ᛁᚾᛏ = 3\n3 : ᛁᚾᛏ"
    );
}

#[test]
fn the_commands() {
    let out =
        says(":grants\n:bindings\nᛚ ᚦᚦ = 1;\n:bindings\n:type ᚦᚦ == 2\n:ascii\nᚦᚦ == 1\n:dance\n");
    assert_eq!(
        out,
        "none\nnone\nᚦᚦ: ᛁᚾᛏ = 1\nᚦᚦ: ᛁᚾᛏ\nᛒᛟᛟᛚ\ntiwaz : \\bool\nthere is no such command; :help lists them"
    );
    assert!(
        session(&["--allow-read=/tmp"], ":grants\n")
            .out
            .contains("--allow-read=/tmp")
    );
    let ran = session(&[], ":type ᛈᚱᛁᚾᛏ(\"RAN\")\n:quit\n1\n");
    assert!(!ran.out.contains("RAN") && !ran.out.contains("1 :"));
}

#[test]
fn it_has_no_grant_and_no_raw_control_character() {
    let ran = session(
        &[],
        "ᚱᛖᚨᛞ_ᛏᛖᚦᛏ(\"/etc/passwd\")\n\"\\u{1b}[2J\"\nᛖᚦᛁᛏ(7)\n1\n",
    );
    assert!(ran.err.starts_with("error[E4001]"));
    assert!(ran.out.contains("\\u{1b}[2J : ᛊᛏᚱ") && !ran.out.contains('\u{1b}'));
    assert_eq!(ran.code, Some(7));
    let ran = session(&["--max-steps=50"], "ᚱ { }\n1\n");
    assert!(ran.err.starts_with("error[E3009]") && ran.out.contains("1 : ᛁᚾᛏ"));
}
