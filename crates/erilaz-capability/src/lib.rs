#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented,
        clippy::indexing_slicing,
        clippy::arithmetic_side_effects,
        clippy::string_slice
    )
)]
//! The one place that touches files and the environment.
//!
//! A running program goes through [`Grants`]: every function of it checks the grants
//! first, and gives [`Denied`] when none covers what is asked. No other crate of Erilaz
//! opens a file or reads a variable. The command itself, which has to read the script it
//! was given and write the files it formats, goes through [`tool`], which checks nothing.
//!
//! A path is made canonical before the check, so that `..` and symbolic links are
//! followed first, and the canonical path is the one that is opened. Between the check
//! and the open a link can still be replaced; `SPEC.md` section 13 says so.

use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};

pub mod tool;

/// What a grant allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Reading a file or directory.
    Read,
    /// Writing a file.
    Write,
    /// Reading a variable of the environment.
    Env,
}

impl Access {
    /// The flag that grants it.
    pub fn flag(self) -> &'static str {
        match self {
            Access::Read => "--allow-read",
            Access::Write => "--allow-write",
            Access::Env => "--allow-env",
        }
    }
}

/// No grant covers what the program asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Denied {
    /// What kind of grant would have been needed.
    pub access: Access,
    /// The path or the variable, as the program gave it.
    pub what: String,
}

/// What a checked operation gives: refused, or tried with this result.
pub type Checked<T> = Result<Result<T, String>, Denied>;

/// One granted path, as it was given and as it is.
#[derive(Clone, Debug)]
struct Granted {
    given: String,
    path: PathBuf,
}

/// The grants of a run. The default is none.
#[derive(Clone, Debug, Default)]
pub struct Grants {
    read: Vec<Granted>,
    write: Vec<Granted>,
    env: Vec<String>,
}

/// A path with every link followed and every `..` resolved. Of a path that does not exist
/// yet, the nearest parent that does, and the names below it.
///
/// A link that leads to nothing is refused: opening it for writing would create the file
/// it names, wherever that is.
fn canonical(path: &Path) -> Option<PathBuf> {
    let mut missing = Vec::new();
    let mut at = path.to_path_buf();
    loop {
        if let Ok(mut found) = at.canonicalize() {
            for name in missing.iter().rev() {
                found.push(name);
            }
            return Some(found);
        }
        if at.symlink_metadata().is_ok() {
            return None;
        }
        match at.components().next_back()? {
            Component::Normal(name) => missing.push(name.to_os_string()),
            _ => return None,
        }
        if !at.pop() {
            return None;
        }
        if at.as_os_str().is_empty() {
            at.push(".");
        }
    }
}

impl Grants {
    /// Grant reading a file, or every file under a directory.
    pub fn allow_read(&mut self, path: &str) -> Result<(), String> {
        self.read.push(granted(path)?);
        Ok(())
    }

    /// Grant writing a file, or every file under a directory.
    pub fn allow_write(&mut self, path: &str) -> Result<(), String> {
        self.write.push(granted(path)?);
        Ok(())
    }

    /// Grant reading one variable.
    pub fn allow_env(&mut self, name: &str) -> Result<(), String> {
        if name.is_empty() || name.contains(['=', '\0', '*']) {
            return Err(format!("`{name}` is not the name of one variable"));
        }
        self.env.push(name.to_string());
        Ok(())
    }

    /// Every grant, as it was given.
    pub fn list(&self) -> Vec<(Access, String)> {
        let paths = |access, list: &[Granted]| -> Vec<(Access, String)> {
            list.iter().map(|g| (access, g.given.clone())).collect()
        };
        let mut out = paths(Access::Read, &self.read);
        out.extend(paths(Access::Write, &self.write));
        out.extend(self.env.iter().map(|n| (Access::Env, n.clone())));
        out
    }

    fn check(&self, access: Access, text: &str) -> Result<PathBuf, Denied> {
        let list = match access {
            Access::Read => &self.read,
            Access::Write => &self.write,
            Access::Env => &Vec::new(),
        };
        canonical(Path::new(text))
            .filter(|path| list.iter().any(|g| path.starts_with(&g.path)))
            .ok_or_else(|| Denied {
                access,
                what: text.to_string(),
            })
    }

    /// Read a file of at most `limit` bytes.
    pub fn read(&self, path: &str, limit: usize) -> Checked<Vec<u8>> {
        let path = self.check(Access::Read, path)?;
        Ok(read_limited(&path, limit).map_err(|e| reason(&e)))
    }

    /// Is there a file or directory of that name?
    pub fn exists(&self, path: &str) -> Result<bool, Denied> {
        Ok(self.check(Access::Read, path)?.exists())
    }

    /// The names in a directory, sorted, at most `limit` of them.
    pub fn list_dir(&self, path: &str, limit: usize) -> Checked<Vec<String>> {
        let path = self.check(Access::Read, path)?;
        Ok(names_in(&path, limit))
    }

    /// Create or empty a file and write to it, or write at its end.
    pub fn write(&self, path: &str, bytes: &[u8], append: bool) -> Checked<()> {
        let path = self.check(Access::Write, path)?;
        let opened = if append {
            OpenOptions::new().append(true).create(true).open(&path)
        } else {
            File::create(&path)
        };
        Ok(opened
            .and_then(|mut file| file.write_all(bytes))
            .map_err(|e| reason(&e)))
    }

    /// The bytes of a variable, or none when it is not set.
    pub fn env(&self, name: &str) -> Result<Option<Vec<u8>>, Denied> {
        if !self.env.iter().any(|n| n == name) {
            return Err(Denied {
                access: Access::Env,
                what: name.to_string(),
            });
        }
        Ok(std::env::var_os(name).map(std::ffi::OsString::into_encoded_bytes))
    }
}

fn granted(path: &str) -> Result<Granted, String> {
    if path.is_empty() {
        return Err("a grant needs a path".to_string());
    }
    canonical(Path::new(path))
        .map(|p| Granted {
            given: path.to_string(),
            path: p,
        })
        .ok_or_else(|| format!("`{path}` does not name a place that can be granted"))
}

fn names_in(path: &Path, limit: usize) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for entry in path.read_dir().map_err(|e| reason(&e))? {
        let name = entry.map_err(|e| reason(&e))?.file_name();
        if names.len() >= limit {
            return Err("the directory has too many entries".to_string());
        }
        names.push(
            name.into_string()
                .map_err(|_| "the directory has a name that is not UTF-8".to_string())?,
        );
    }
    names.sort();
    Ok(names)
}

fn read_limited(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let most = u64::try_from(limit).unwrap_or(u64::MAX);
    File::open(path)?
        .take(most.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::from(ErrorKind::FileTooLarge));
    }
    Ok(bytes)
}

/// Why an operation failed, in the same words on every system.
fn reason(e: &io::Error) -> String {
    match e.kind() {
        ErrorKind::NotFound => "not found".to_string(),
        ErrorKind::PermissionDenied => "permission denied by the system".to_string(),
        ErrorKind::IsADirectory => "it is a directory".to_string(),
        ErrorKind::NotADirectory => "it is not a directory".to_string(),
        ErrorKind::FileTooLarge => "the file is too large".to_string(),
        ErrorKind::StorageFull => "no space left".to_string(),
        _ => "the system reported an error".to_string(),
    }
}
