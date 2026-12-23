//! What the tests of the command share: they run the binary as a user does.
#![allow(dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// What a run gave.
#[derive(Debug)]
pub struct Ran {
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
}

/// The root of the repository.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// Run `erilaz` in a directory.
pub fn erilaz_in(dir: &Path, args: &[&str], input: &[u8]) -> Ran {
    let mut child = Command::new(env!("CARGO_BIN_EXE_erilaz"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    let feeder = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let done = child.wait_with_output().unwrap();
    feeder.join().unwrap();
    Ran {
        code: done.status.code(),
        out: String::from_utf8(done.stdout).unwrap(),
        err: String::from_utf8(done.stderr).unwrap(),
    }
}

/// A directory of its own for a test, removed at the end.
pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new() -> Dir {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("erilaz-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir.canonicalize().unwrap())
    }

    pub fn write(&self, name: &str, text: impl AsRef<[u8]>) -> &Dir {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        self
    }

    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap()
    }

    pub fn run(&self, args: &[&str]) -> Ran {
        erilaz_in(&self.0, args, b"")
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Run a script with flags.
pub fn script(flags: &[&str], source: &str) -> Ran {
    let dir = Dir::new();
    dir.write("t.erz", source);
    let mut args = vec!["run"];
    args.extend(flags);
    args.push("t.erz");
    dir.run(&args)
}

/// Run a script that must succeed, and give what it printed.
pub fn prints(source: &str) -> String {
    let ran = script(&[], source);
    assert_eq!(ran.code, Some(0), "{source}\n{}", ran.err);
    assert_eq!(ran.err, "", "{source}");
    ran.out
}

/// Run a script that must fail with a code of the diagnostics.
pub fn fails(flags: &[&str], source: &str, exit: i32, code: &str) -> Ran {
    let ran = script(flags, source);
    assert_eq!(ran.code, Some(exit), "{source}\n{}{}", ran.out, ran.err);
    assert!(
        ran.err.starts_with(&format!("error[{code}]")),
        "{source}\nexpected {code}, got\n{}",
        ran.err
    );
    ran
}
