//! Programs the type checker must reject. Each would print `RAN` first if it ran.
//!
//! A program stands in `ill_typed/` with the exact text of its diagnostics beside it.
//! `ERILAZ_BLESS=1` writes that text anew; read the difference before it is committed.

mod common;

use common::{Dir, root};
use erilaz_core::Code;

#[test]
fn each_is_rejected_with_its_diagnostic_and_none_runs() {
    let dir = root().join("crates/erilaz/tests/ill_typed");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".erz"))
        .collect();
    names.sort();
    let mut codes = Vec::new();
    for name in &names {
        let source = std::fs::read_to_string(dir.join(name)).unwrap();
        assert!(source.starts_with("\\println(\"RAN\");\n"), "{name}");
        let here = Dir::new();
        here.write(name, &source);
        let ran = here.run(&["run", name]);
        assert_eq!(ran.out, "", "{name} ran");
        assert_eq!(ran.code, Some(2), "{name}: {}", ran.err);
        let expected = dir.join(name.replace(".erz", ".err"));
        if std::env::var_os("ERILAZ_BLESS").is_some() {
            std::fs::write(&expected, &ran.err).unwrap();
        }
        assert_eq!(
            ran.err,
            std::fs::read_to_string(&expected).unwrap(),
            "{name}"
        );
        // The name of the file begins with the code it is about.
        let code = &name[..5];
        assert!(
            ran.err.contains(&format!("error[{code}]")),
            "{name}: {}",
            ran.err
        );
        codes.push(code.to_string());
        assert_eq!(here.run(&["check", name]).code, Some(2), "{name}");
    }
    for code in Code::ALL.iter().filter(|c| (2000..3000).contains(&c.0)) {
        assert!(
            codes.contains(&code.to_string()),
            "no program is about {code}"
        );
    }
}
