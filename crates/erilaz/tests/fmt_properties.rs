//! The formatter through the command: ASCII and back again, on generated programs. The
//! properties of the formatter itself have their own tests in `erilaz-fmt`.

mod common;
#[path = "../../erilaz-fmt/tests/support/progs.rs"]
#[allow(dead_code)]
mod progs;

use common::Dir;

const PROGRAMS: u64 = 300;

#[test]
fn ascii_and_back_gives_the_canonical_file() {
    let dir = Dir::new();
    let name = |seed: u64| format!("p{seed:04}.erz");
    for seed in 0..PROGRAMS {
        dir.write(&name(seed), progs::program(seed, seed % 2 == 0));
    }
    let all = || -> Vec<String> { (0..PROGRAMS).map(|s| dir.read(&name(s))).collect() };
    let fmt = |flags: &[&str]| {
        let mut args = vec!["fmt"];
        args.extend(flags);
        args.push(".");
        let ran = dir.run(&args);
        (ran.code, ran.out)
    };
    let quiet = (Some(0), String::new());

    assert_eq!(fmt(&[]), quiet);
    let runes = all();
    // It is idempotent, and `--check` agrees.
    assert_eq!(fmt(&["--check"]), quiet);
    assert_eq!(fmt(&[]), quiet);
    assert_eq!(all(), runes);

    // `--check --ascii` names every file that would change, and changes none.
    let (code, listed) = fmt(&["--check", "--ascii"]);
    assert_eq!(code, Some(5));
    assert!(listed.lines().count() > PROGRAMS as usize / 2);
    assert_eq!(all(), runes);

    assert_eq!(fmt(&["--ascii"]), quiet);
    let ascii = all();
    assert_ne!(ascii, runes);
    assert_eq!(fmt(&["--check", "--ascii"]), quiet);
    assert_eq!(fmt(&[]), quiet);
    assert_eq!(all(), runes);
    for (a, r) in ascii.iter().zip(&runes) {
        let parse = |s: &str| erilaz_syntax::parse_source(s.as_bytes()).unwrap();
        assert!(parse(a) == parse(r));
    }
}
