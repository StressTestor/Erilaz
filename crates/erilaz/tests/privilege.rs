//! Grants (SPEC 13) and the rules on hostile text and secrets (GOAL 9.7 and 9.11).

mod common;

use common::{Dir, Ran, fails, prints};
use std::os::unix::fs::symlink;

fn run(dir: &Dir, flags: &[&str], source: &str) -> Ran {
    dir.write("t.erz", source);
    let mut args = vec!["run"];
    args.extend(flags);
    args.push("t.erz");
    dir.run(&args)
}

fn denied(dir: &Dir, flags: &[&str], source: &str) {
    let ran = run(dir, flags, &format!("{source}\n\\println(\"RAN ON\");"));
    assert_eq!(
        ran.code,
        Some(4),
        "{flags:?} {source}\n{}{}",
        ran.out,
        ran.err
    );
    assert!(ran.err.starts_with("error[E4001]"), "{}", ran.err);
    assert_eq!(ran.out, "");
}

fn allowed(dir: &Dir, flags: &[&str], expr: &str, want: &str) {
    let ran = run(dir, flags, &format!("\\print(\\str({expr}));"));
    assert_eq!(
        (ran.code, ran.out.as_str()),
        (Some(0), want),
        "{flags:?} {expr}\n{}",
        ran.err
    );
}

fn place() -> Dir {
    let dir = Dir::new();
    dir.write("in/a.txt", "alpha")
        .write("in/deep/b.txt", "beta")
        .write("inside.txt", "a neighbour with the same beginning")
        .write("secret.txt", "secret");
    symlink(dir.0.join("secret.txt"), dir.0.join("in/link")).unwrap();
    symlink(dir.0.join("in/a.txt"), dir.0.join("in/fine")).unwrap();
    symlink(&dir.0, dir.0.join("in/up")).unwrap();
    symlink(dir.0.join("not-there.txt"), dir.0.join("in/dangling")).unwrap();
    dir
}

#[test]
fn nothing_is_allowed_without_a_grant() {
    let dir = place();
    for call in [
        "\\read_text(\"in/a.txt\");",
        "\\read_bytes(\"in/a.txt\");",
        "\\file_exists(\"in/a.txt\");",
        "\\list_dir(\"in\");",
        "\\write_text(\"in/a.txt\", \"x\");",
        "\\append_text(\"in/a.txt\", \"x\");",
        "\\write_bytes(\"in/a.txt\", \\to_bytes(\"x\"));",
        "\\setting(\"HOME\");",
        "\\sealed_setting(\"HOME\");",
        // Neither is a question whether something is there.
        "\\read_text(\"in/lost.txt\");",
        "\\setting(\"ERILAZ_NOT_SET\");",
    ] {
        denied(&dir, &[], call);
    }
    assert_eq!(dir.read("in/a.txt"), "alpha");
}

#[test]
fn a_grant_covers_what_it_names_and_nothing_beside_it() {
    let dir = place();
    let read = &["--allow-read=in"][..];
    allowed(&dir, read, "\\read_text(\"in/a.txt\")", "ᛟᚲ(\"alpha\")");
    allowed(
        &dir,
        read,
        "\\read_text(\"in/deep/../deep/b.txt\")",
        "ᛟᚲ(\"beta\")",
    );
    allowed(&dir, read, "\\read_text(\"in/fine\")", "ᛟᚲ(\"alpha\")");
    allowed(
        &dir,
        read,
        "\\read_text(\"in/lost.txt\")",
        "ᛖᚱᚱ(\"not found\")",
    );
    allowed(
        &dir,
        read,
        "\\read_text(\"in\")",
        "ᛖᚱᚱ(\"it is a directory\")",
    );
    allowed(&dir, read, "\\file_exists(\"in/lost.txt\")", "ᚾ");
    allowed(&dir, read, "\\list_dir(\"in/deep\")", "ᛟᚲ([\"b.txt\"])");
    for path in [
        "secret.txt",
        "inside.txt",
        "in/../secret.txt",
        "in/deep/../../secret.txt",
        "in/link",
        "in/up/secret.txt",
        "in/up/in/../secret.txt",
        "in/dangling",
        "in/lost/../../secret.txt",
        "/etc/passwd",
        ".",
    ] {
        denied(&dir, read, &format!("\\read_text(\"{path}\");"));
    }
    // Reading is not writing, and one file is not its directory.
    denied(&dir, read, "\\write_text(\"in/a.txt\", \"x\");");
    denied(&dir, &["--allow-write=in"], "\\read_text(\"in/a.txt\");");
    denied(
        &dir,
        &["--allow-read=in/a.txt"],
        "\\read_text(\"in/deep/b.txt\");",
    );
}

#[test]
fn a_script_writes_only_where_it_may() {
    let dir = place();
    let write = &["--allow-write=in"][..];
    allowed(
        &dir,
        write,
        "\\write_text(\"in/new.txt\", \"one\")",
        "ᛟᚲ(())",
    );
    allowed(
        &dir,
        write,
        "\\append_text(\"in/new.txt\", \" two\")",
        "ᛟᚲ(())",
    );
    assert_eq!(dir.read("in/new.txt"), "one two");
    allowed(
        &dir,
        write,
        "\\write_text(\"in/no/new.txt\", \"one\")",
        "ᛖᚱᚱ(\"not found\")",
    );
    for path in [
        "in/link",
        "in/dangling",
        "in/up/made.txt",
        "in/../made.txt",
        "made.txt",
    ] {
        denied(&dir, write, &format!("\\write_text(\"{path}\", \"x\");"));
    }
    assert_eq!(dir.read("secret.txt"), "secret");
    assert!(!dir.0.join("not-there.txt").exists());
    // A file that does not exist yet can be granted by name.
    let one = &["--allow-write=made.txt"][..];
    allowed(&dir, one, "\\write_text(\"made.txt\", \"x\")", "ᛟᚲ(())");
    denied(&dir, one, "\\write_text(\"made.txt.old\", \"x\");");
}

#[test]
fn the_environment_is_granted_by_exact_name() {
    let dir = Dir::new();
    let home = std::env::var("PATH").unwrap();
    let ran = run(
        &dir,
        &["--allow-env=PATH"],
        "\\print(\\setting(\"PATH\").\\unwrap());",
    );
    assert_eq!(ran.out, home);
    allowed(
        &dir,
        &["--allow-env=PATH"],
        "\\sealed_setting(\"PATH\")",
        "ᛊᛟᛗᛖ(<sealed>)",
    );
    allowed(
        &dir,
        &["--allow-env=ERILAZ_NOT_SET"],
        "\\setting(\"ERILAZ_NOT_SET\")",
        "ᚾᛟᚾᛖ",
    );
    denied(&dir, &["--allow-env=PATHS"], "\\setting(\"PATH\");");
    assert_eq!(run(&dir, &["--allow-env=*"], "").code, Some(1));
}

#[test]
fn the_grants_a_script_can_use_are_listed_without_running_it() {
    let dir = Dir::new();
    dir.write(
        "report.erz",
        "\\println(\"RAN\");\n\
         laukaz \\in = \\read_text(\"data/in.json\");\n\
         laukaz \\key = \\sealed_setting(\"REPORT_KEY\");\n\
         fehu \\put(\\path: \\path) -> () { \\path.\\write_text(\"x\"); }\n\
         laukaz \\ask = \\setting;\n\
         \\println(\\str(\"b.txt\".\\file_exists()));\n",
    );
    let ran = dir.run(&["check", "--grants", "report.erz"]);
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    assert_eq!(
        ran.out,
        "read   report.erz:2:14   \\read_text        \"data/in.json\"\n\
         env    report.erz:3:15   \\sealed_setting   \"REPORT_KEY\"\n\
         write  report.erz:4:39   \\write_text       not a literal\n\
         env    report.erz:5:15   \\setting          not called here\n\
         read   report.erz:6:23   \\file_exists      \"b.txt\"\n"
    );
}

#[test]
fn printing_never_drives_the_terminal() {
    let source = "laukaz \\ss = \"\\u{1b}[2J\\r\\0\\u{7f}\\u{9b}\\ta\\nb\";\n";
    let safe = "\\u{1b}[2J\\r\\0\\u{7f}\\u{9b}\ta\nb";
    assert_eq!(prints(&format!("{source}\\print(\\ss);")), safe);
    assert_eq!(
        prints(&format!("{source}\\println(\\ss);")),
        format!("{safe}\n")
    );
    let dir = Dir::new();
    let ran = run(&dir, &[], &format!("{source}\\eprintln(\\ss);"));
    assert_eq!(ran.err, format!("{safe}\n"));
    // Raw output has to be asked for by name.
    assert_eq!(
        prints(&format!("{source}\\print_raw(\\ss);")),
        "\u{1b}[2J\r\0\u{7f}\u{9b}\ta\nb"
    );
    // A diagnostic that quotes a text of the program quotes it safely.
    let ran = fails(
        &[],
        &format!("{source}\\must((\\none: \\option<\\int>), \\ss);"),
        3,
        "E3004",
    );
    assert!(
        !ran.err.contains('\u{1b}') && ran.err.contains("\\u{1b}[2J"),
        "{}",
        ran.err
    );
}

#[test]
fn a_sealed_value_shows_in_no_output() {
    let source = "sowilo \\login { \\name: \\str, \\word: \\sealed }\n\
         laukaz \\xx = \\login(\"odin\", \\seal(\"hunter2\"));\n\
         \\println(\\str(\\xx)); \\println(\\str([\\some(\\xx.\\word)])); \\println(\\str({1: \\xx}));\n\
         laukaz \\rr: \\result<\\int, \\sealed> = \\err(\\xx.\\word);\n\
         \\eprintln(\\str(\\rr));\n\
         \\rr.\\unwrap();\n";
    let ran = common::script(&[], source);
    assert_eq!(ran.code, Some(3));
    assert!(ran.out.contains("<sealed>") && ran.err.contains("<sealed>"));
    let echoed = ran.err.replace("\\seal(\"hunter2\")", "");
    assert!(
        !ran.out.contains("hunter2") && !echoed.contains("hunter2"),
        "{}",
        ran.err
    );
    assert!(!ran.out.contains("68756e74657232"));
    assert_eq!(
        prints("\\print(\\to_text(\\unseal(\\seal(\"hunter2\"))).\\unwrap());"),
        "hunter2"
    );
}

#[test]
fn a_joined_path_stays_below_its_base() {
    let source = |name: &str| {
        format!(
            "laukaz \\base: \\path = \"up\"; \\print(\\str(\\base.\\join_path({name}).\\is_ok()));"
        )
    };
    for good in ["a", "a/b", "...", "a..b", ".hidden"] {
        assert_eq!(prints(&source(&format!("\"{good}\""))), "ᛏ", "{good}");
    }
    for bad in [
        "", ".", "..", "/a", "a/", "a//b", "a/../b", "./a", "a\\\\b", "a\\nb", "a\\0",
    ] {
        assert_eq!(prints(&source(&format!("\"{bad}\""))), "ᚾ", "{bad}");
    }
}

#[test]
fn hidden_characters_are_rejected_wherever_they_stand() {
    // The lexer's own tests go through the whole table; this is the command.
    for c in ['\u{200b}', '\u{e0041}', '\u{1b}', '\u{feff}', '\u{ad}'] {
        for source in [
            format!("# a{c}b\n"),
            format!("\\print(\"a{c}b\");"),
            format!("\\print(`a{c}`);"),
        ] {
            let ran = fails(&[], &source, 2, "E0015");
            assert!(!ran.err.contains(c));
        }
    }
    fails(&[], "# \u{202e}\n", 2, "E0002");
}
