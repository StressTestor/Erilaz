//! The files of the command line itself: the script it runs, and the files it formats.
//! Nothing here is reached by a running program.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Read a source file of at most `limit` bytes, or one byte more than that, so that the
/// lexer reports a file that is too large.
pub fn read_source(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    let most = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    fs::File::open(path)?.take(most).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Replace a source file. The new text is written beside it first and moved over it, so
/// that a write that fails leaves the old file whole.
pub fn replace_source(path: &Path, text: &str) -> io::Result<()> {
    let path = path.canonicalize()?;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let beside = path.with_file_name(name);
    let done = fs::write(&beside, text)
        .and_then(|()| fs::set_permissions(&beside, fs::metadata(&path)?.permissions()))
        .and_then(|()| fs::rename(&beside, &path));
    if done.is_err() {
        let _ = fs::remove_file(&beside);
    }
    done
}

/// Every `.erz` file at or below a path, sorted. `target` and `.git` are skipped, and
/// links to directories are not followed.
pub fn sources(path: &Path) -> io::Result<Vec<PathBuf>> {
    if !fs::metadata(path)?.is_dir() {
        return Ok(vec![path.to_path_buf()]);
    }
    let mut out = Vec::new();
    let mut work = vec![path.to_path_buf()];
    while let Some(dir) = work.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let name = entry.file_name();
            let path = entry.path();
            if kind.is_dir() && name != "target" && name != ".git" {
                work.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|e| e == "erz") {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}
