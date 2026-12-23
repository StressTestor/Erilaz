//! What programs do: evaluation, value semantics, the library, and every runtime error.

mod common;

use common::{Dir, fails, prints, script};

fn shows(expr: &str, want: &str) {
    assert_eq!(
        prints(&format!("\\println(\\str({expr}));")),
        format!("{want}\n"),
        "{expr}"
    );
}

#[test]
fn every_runtime_error_has_its_code() {
    for (source, code) in [
        ("\\max_int() + 1;", "E3001"),
        ("\\min_int() - 1;", "E3001"),
        ("\\max_int() * 2;", "E3001"),
        ("-\\min_int();", "E3001"),
        ("\\min_int() / -1;", "E3001"),
        ("\\abs(\\min_int());", "E3001"),
        ("\\sum([\\max_int(), 1]);", "E3001"),
        ("1 / 0;", "E3002"),
        ("1 % 0;", "E3002"),
        ("[1][1];", "E3003"),
        ("[1][-1];", "E3003"),
        ("\\to_bytes(\"a\")[1];", "E3003"),
        ("{\"a\": 1}[\"b\"];", "E1001"),
        ("laukaz \\mm = {\"a\": 1}; \\mm[\"b\"];", "E3003"),
        ("laukaz uruz \\xs = [1]; \\xs[1] = 2;", "E3003"),
        ("laukaz uruz \\xs = [1]; \\xs.\\take(1);", "E3003"),
        (
            "laukaz \\xx: \\option<\\int> = \\none; \\xx.\\unwrap();",
            "E3004",
        ),
        (
            "laukaz \\xx: \\result<\\int, \\str> = \\err(\"no\"); \\xx.\\must(\"why\");",
            "E3004",
        ),
        ("fehu \\ff() -> \\int { \\ff() } \\ff();", "E3005"),
        ("\\range(\\max_int());", "E3006"),
        ("\\range(\\min_int(), \\max_int());", "E3006"),
        ("laukaz uruz \\xs = [1]; \\xs.\\insert(2, 1);", "E3007"),
        ("\\to_int(0.0 / 0.0);", "E3007"),
        ("\\to_int(9223372036854775808.0);", "E3007"),
        ("\\shift_left(1, 64);", "E3007"),
        ("\\shift_right(1, -1);", "E3007"),
        ("\\split(\"a\", \"\");", "E3007"),
        ("\\rewrite(\"a\", \"\", \"b\");", "E3007"),
        ("laukaz \\mm = {1: 1, 1: 2};", "E3007"),
        ("\\json_str(\\to_json(0.0 / 0.0));", "E3007"),
        ("\\read_text(\"x\");", "E4001"),
    ] {
        let exit = match &code[..2] {
            "E1" => 2,
            "E4" => 4,
            _ => 3,
        };
        fails(&[], source, exit, code);
    }
}

#[test]
fn a_runtime_error_names_the_calls_that_led_to_it() {
    let ran = fails(
        &[],
        "fehu \\half(\\nn: \\int) -> \\int { 10 / \\nn }\n\
         fehu \\outer(\\nn: \\int) -> \\int { [\\nn].\\map(|\\xx| \\half(\\xx))[0] }\n\
         \\println(\"before\");\n\\outer(0);\n",
        3,
        "E3002",
    );
    // What was printed before the error is not lost.
    assert_eq!(ran.out, "before\n");
    for line in [
        "t.erz:1:33",
        "in `ᚺᚨᛚᚠ` (`\\half`), called at t.erz:2:51",
        "in a closure, called at t.erz:2:34",
        "in `ᛟᚢᛏᛖᚱ` (`\\outer`), called at t.erz:4:1",
    ] {
        assert!(ran.err.contains(line), "{line} is not in\n{}", ran.err);
    }
}

#[test]
fn arithmetic() {
    for (e, want) in [
        ("-7 / 2", "-3"),
        ("-7 % 2", "-1"),
        ("7 % -2", "1"),
        ("\\min_int() % -1", "0"),
        ("1.0 / 0.0", "inf"),
        ("-(1.0 / 0.0)", "-inf"),
        ("0.0 / 0.0", "NaN"),
        ("0.1 + 0.2", "0.30000000000000004"),
        ("2.0", "2.0"),
        ("\\round(2.5)", "3.0"),
        ("\\round(-2.5)", "-3.0"),
        ("\\to_int(-2.9)", "-2"),
        ("\\to_int(-9223372036854775808.0)", "-9223372036854775808"),
        ("\\bit_and(12, 10)", "8"),
        ("\\bit_not(0)", "-1"),
        ("\\shift_right(-1, 60)", "15"),
        ("\\shift_left(3, 63)", "-9223372036854775808"),
        ("0yᚢᚠ", "16"),
        ("[3.0, 0.5, -1.0].\\sort()", "[-1.0, 0.5, 3.0]"),
    ] {
        shows(e, want);
    }
}

#[test]
fn display_reads_back() {
    for (e, want) in [
        ("()", "()"),
        ("tiwaz", "ᛏ"),
        ("[\"a\\\"\\n\\u{200b}\"]", "[\"a\\\"\\n\\u{200b}\"]"),
        (
            "({1: [\\some(\\none), \\some(\\some(naudiz))]}: \\map<\\int, \\list<\\option<\\option<\\bool>>>>)",
            "{1: [ᛊᛟᛗᛖ(ᚾᛟᚾᛖ), ᛊᛟᛗᛖ(ᛊᛟᛗᛖ(ᚾ))]}",
        ),
        ("\\to_bytes(\"az\")", "<bytes 617a>"),
        ("\\to_bytes(\"\")", "<bytes>"),
        ("\\sqrt", "<builtin ᛊᛜᚱᛏ>"),
        ("|| 1", "<closure>"),
        ("(\"a/b\": \\path)", "a/b"),
        ("[(\"a/b\": \\path)]", "[\"a/b\"]"),
    ] {
        shows(e, want);
    }
}

#[test]
fn a_copy_is_a_copy() {
    assert_eq!(
        prints(
            "laukaz uruz \\aa = [[1], [2]];\n\
             laukaz \\bb = \\aa;\n\
             laukaz \\first = \\aa[0];\n\
             \\aa[0].\\push(9);\n\
             \\aa.\\push(\\aa[0]);\n\
             laukaz \\see = || \\aa.\\length();\n\
             \\aa.\\wipe();\n\
             \\println(\\str(\\bb) + \\str(\\first) + \\str(\\aa) + \\str(\\see()));\n\
             fehu \\grow(\\xs: \\list<\\int>) -> \\list<\\int> { laukaz uruz \\xs = \\xs; \\xs.\\push(0); \\xs }\n\
             laukaz uruz \\zz = [1];\n\
             raido \\xx ingwaz \\zz { \\zz.\\push(\\xx); }\n\
             \\println(\\str(\\grow(\\zz)) + \\str(\\zz));\n",
        ),
        "[[1], [2]][1][]3\n[1, 1, 0][1, 1]\n"
    );
}

#[test]
fn loops_scopes_and_shadowing() {
    assert_eq!(
        prints(
            "laukaz uruz \\out = [0];\n\
             raido \\nn ingwaz \\range(10) {\n\
               isaz \\nn == 2 { kauna; }\n\
               isaz \\nn == 5 { berkanan; }\n\
               \\out.\\push(\\nn);\n\
             }\n\
             \\println(\\str(\\out));\n\
             laukaz \\xx = 1;\n\
             isaz tiwaz { laukaz \\xx = \\xx + 1; \\println(\\str(\\xx)); }\n\
             laukaz \\xx = \\str(\\xx) + \"!\";\n\
             \\println(\\xx);\n\
             fehu \\find_it(\\xs: \\list<\\int>) -> \\option<\\int> {\n\
               raido \\xx ingwaz \\xs { isaz \\xx > 2 { gebo \\some(\\xx); } }\n\
               \\none\n\
             }\n\
             \\println(\\str(\\find_it([1, 2, 3, 4])) + \\str(\\find_it([])));\n\
             laukaz \\add = |\\aa: \\int| |\\bb: \\int| \\aa + \\bb;\n\
             \\println(\\str(\\add(3)(4)));\n",
        ),
        "[0, 0, 1, 3, 4]\n2\n1!\nᛊᛟᛗᛖ(3)ᚾᛟᚾᛖ\n7\n"
    );
}

#[test]
fn both_sides_of_a_logical_operator_only_when_needed() {
    assert_eq!(
        prints(
            "fehu \\say(\\bb: \\bool) -> \\bool { \\print(\"x\"); \\bb }\n\
             \\println(\\str(\\say(naudiz) && \\say(tiwaz)));\n\
             \\println(\\str(\\say(tiwaz) || \\say(tiwaz)));\n\
             \\println(\\str(\\say(tiwaz) && \\say(tiwaz)));\n",
        ),
        "xᚾ\nxᛏ\nxxᛏ\n"
    );
}

#[test]
fn texts_lists_and_maps() {
    for (e, want) in [
        ("\"héllo\".\\length()", "5"),
        ("\"héllo\".\\byte_length()", "6"),
        ("\"héllo\".\\find(\"l\")", "ᛊᛟᛗᛖ(2)"),
        ("\"héllo\".\\substring(1, 3)", "ᛟᚲ(\"él\")"),
        (
            "\"héllo\".\\substring(3, 6)",
            "ᛖᚱᚱ(\"the range is not inside the text\")",
        ),
        ("\"a,b,,\".\\split(\",\")", "[\"a\", \"b\", \"\", \"\"]"),
        ("[\"a\", \"b\"].\\join(\"-\")", "a-b"),
        ("\"aaa\".\\rewrite(\"aa\", \"b\")", "ba"),
        ("\"ᚠ\".\\ord()", "ᛟᚲ(5792)"),
        (
            "\\glyph(55296)",
            "ᛖᚱᚱ(\"the number is not that of a code point\")",
        ),
        (
            "\\parse_int(\"-9223372036854775808\")",
            "ᛊᛟᛗᛖ(-9223372036854775808)",
        ),
        (
            "[\"+1\", \" 1\", \"\", \"-\", \"1_0\", \"9223372036854775808\"].\\map(\\parse_int).\\filter(\\is_some)",
            "[]",
        ),
        (
            "[\"1\", \"-1.5e3\", \"inf\", \"1e999\", \".5\", \"1.\"].\\map(\\parse_float)",
            "[ᛊᛟᛗᛖ(1.0), ᛊᛟᛗᛖ(-1500.0), ᚾᛟᚾᛖ, ᚾᛟᚾᛖ, ᚾᛟᚾᛖ, ᚾᛟᚾᛖ]",
        ),
        ("[1, 2, 3].\\segment(1, 2)", "ᛟᚲ([2])"),
        (
            "[1, 2, 3].\\segment(2, 1)",
            "ᛖᚱᚱ(\"the range is not inside the list\")",
        ),
        ("[1, 2, 3].\\flip()", "[3, 2, 1]"),
        ("[1, 2, 3].\\rest()", "[2, 3]"),
        ("[1, 2, 3].\\has(2)", "ᛏ"),
        (
            "[1, 2, 3].\\fold(\"\", |\\ss, \\nn| \\ss + \\str(\\nn))",
            "123",
        ),
        (
            "[\"bb\", \"a\", \"aa\", \"b\"].\\sort_by(|\\xx, \\yy| \\xx.\\length() - \\yy.\\length())",
            "[\"a\", \"b\", \"bb\", \"aa\"]",
        ),
        ("({\"a\": 1} == {\"a\": 1})", "ᛏ"),
        ("({1: \"a\", 2: \"b\"}).\\items()", "[\"a\", \"b\"]"),
        ("\\min(1.5, 0.5)", "0.5"),
        ("\\ok_inner((\\ok(1): \\result<\\int, \\str>))", "ᛊᛟᛗᛖ(1)"),
        (
            "\\from_list([1, 256])",
            "ᛖᚱᚱ(\"an element is not from 0 to 255\")",
        ),
        (
            "\\to_text(\\parse_hex(\"ff\").\\unwrap())",
            "ᛖᚱᚱ(\"the bytes are not UTF-8\")",
        ),
    ] {
        shows(e, want);
    }
    assert_eq!(
        prints(
            "laukaz uruz \\mm = {\"b\": 1, \"a\": 2};\n\
             \\mm[\"b\"] = 3; \\mm.\\set(\"z\", 4);\n\
             \\print(\\str(\\mm.\\take(\"a\")) + \\str(\\mm.\\take(\"a\")) + \\str(\\mm));\n\
             laukaz uruz \\xs = [1, 2];\n\
             \\xs.\\insert(2, 3); \\xs.\\insert(0, 0);\n\
             \\print(\\str(\\xs.\\take(1)) + \\str(\\xs.\\pop()) + \\str(\\xs));\n",
        ),
        "ᛊᛟᛗᛖ(2)ᚾᛟᚾᛖ{\"b\": 3, \"z\": 4}1ᛊᛟᛗᛖ(3)[0, 2]"
    );
}

#[test]
fn json_goes_there_and_back() {
    let types = "sowilo \\in { \\ff: \\float, \\uu: () }\n\
        ansuz \\kind { \\plain, \\both(\\int, \\list<\\in>) }\n\
        sowilo \\all { \\aa: \\kind, \\bb: \\kind, \\mm: \\map<\\str, \\bool>, \\jj: \\json, \\oo: \\option<\\int> }\n";
    assert_eq!(
        prints(&format!(
            "{types}laukaz \\xx = \\all(\\plain, \\both(1, [\\in(2.5, ())]), {{\"k\": tiwaz}}, \\to_json([1]), \\none);\n\
             laukaz \\text = \\json_str(\\to_json(\\xx));\n\
             \\println(\\text);\n\
             laukaz \\yy: \\result<\\all, \\str> = \\json_parse(\\text).\\unwrap().\\dekode();\n\
             \\println(\\str(\\yy.\\unwrap() == \\xx));\n"
        )),
        "{\"aa\":{\"plain\":null},\"bb\":{\"both\":[1,[{\"ff\":2.5,\"uu\":null}]]},\"mm\":{\"k\":true},\"jj\":[1],\"oo\":null}\nᛏ\n"
    );
    for (json, want) in [
        ("{}", "field `aa` is missing"),
        (
            "{\"aa\":{\"none\":null}}",
            "field `aa`: unknown variant \"none\"",
        ),
        (
            "{\"aa\":{\"plain\":[]}}",
            "field `aa`: variant `plain`: expected null",
        ),
        (
            "{\"aa\":{\"plain\":null},\"bb\":{\"both\":[1]}}",
            "field `bb`: variant `both`: expected a list of 2",
        ),
        ("[]", "expected a map, found a list"),
    ] {
        assert_eq!(
            prints(&format!(
                "{types}laukaz \\yy: \\result<\\all, \\str> = \\json_parse(`{json}`).\\unwrap().\\dekode();\n\
                 \\print(\\yy.\\err_inner().\\unwrap());"
            )),
            want
        );
    }
}

#[test]
fn names_of_builtins_can_be_taken_below_the_declaration() {
    assert_eq!(
        prints(
            "\\println(\\trim(\" a \"));\n\
             fehu \\trim(\\ss: \\str) -> \\str { \"mine\" }\n\
             \\println(\\trim(\" a \"));\n",
        ),
        "a\nmine\n"
    );
}

#[test]
fn functions_share_the_bindings_above_them() {
    assert_eq!(
        prints(
            "laukaz uruz \\total = 0;\n\
             fehu \\add(\\nn: \\int) -> () { \\total = \\total + \\nn; }\n\
             \\add(2); \\add(3);\n\
             \\println(\\str(\\total));\n",
        ),
        "5\n"
    );
}

#[test]
fn input_arguments_and_exit() {
    let dir = Dir::new();
    dir.write(
        "t.erz",
        "\\println(\\str(\\args()));\n\
         raido { mannaz \\read_line().\\unwrap() {\n\
           \\some(\\line) => \\println(\\show(\\line)),\n\
           \\none => \\exit(300),\n\
         } }\n",
    );
    let ran = common::erilaz_in(
        &dir.0,
        &["run", "t.erz", "--allow-read=/", "b c"],
        b"one\r\n\ntwo",
    );
    assert_eq!(
        ran.out,
        "[\"--allow-read=/\", \"b c\"]\n\"one\"\n\"\"\n\"two\"\n"
    );
    assert_eq!(ran.code, Some(300 & 255));
}

#[test]
fn a_reader_that_leaves_is_no_error() {
    use std::process::{Command, Stdio};
    let dir = Dir::new();
    dir.write("t.erz", "raido { \\println(\"again\"); }");
    let mut child = Command::new(env!("CARGO_BIN_EXE_erilaz"))
        .args(["run", "t.erz"])
        .current_dir(&dir.0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let done = child.wait_with_output().unwrap();
    assert_eq!(done.status.code(), Some(0));
    assert!(done.stderr.is_empty());
}

#[test]
fn the_command_line() {
    let dir = Dir::new();
    dir.write("good.erz", "ᛈᚱᛁᚾᛏᛚᚾ(\"a\");\n")
        .write("sub/ugly.erz", "\\println( \"a\" ) ;")
        .write("sub/target/skipped.erz", "\\println( \"a\" ) ;")
        .write("bad.erz", "gebo gebo gebo (");
    for (args, code) in [
        (vec![], 1),
        (vec!["dance"], 1),
        (vec!["run"], 1),
        (vec!["run", "--fast", "good.erz"], 1),
        (vec!["run", "lost.erz"], 1),
        (vec!["check"], 1),
        (vec!["check", "good.erz"], 0),
        (vec!["check", "bad.erz"], 2),
        (vec!["help"], 0),
        (vec!["--version"], 0),
        (vec!["fmt"], 1),
        (vec!["fmt", "--check", "good.erz"], 0),
        (vec!["fmt", "--check", "sub"], 5),
        (vec!["fmt", "--check", "."], 2),
        (vec!["fmt", "lost"], 1),
    ] {
        assert_eq!(dir.run(&args).code, Some(code), "{args:?}");
    }
    // A file that does not parse is left as it is, and the others are formatted.
    assert_eq!(dir.run(&["fmt", "."]).code, Some(2));
    assert_eq!(dir.read("bad.erz"), "gebo gebo gebo (");
    assert_eq!(dir.read("sub/ugly.erz"), "ᛈᚱᛁᚾᛏᛚᚾ(\"a\");\n");
    assert_eq!(dir.read("sub/target/skipped.erz"), "\\println( \"a\" ) ;");
    assert_eq!(script(&[], "").code, Some(0));
}
