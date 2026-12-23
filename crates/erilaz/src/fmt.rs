//! `erilaz fmt`.

use std::path::Path;

use erilaz_capability::tool::{read_source, replace_source, sources};
use erilaz_core::SourceFile;
use erilaz_core::limits::MAX_SOURCE_BYTES;
use erilaz_fmt::format_on_this_stack;

use crate::{complain, exit, report, say};

/// Format files and directories. A file that does not parse is reported and left as it
/// is, and the others are still formatted.
pub fn fmt(paths: &[String], check: bool, ascii: bool) -> i32 {
    let mut code = exit::OK;
    let mut files = Vec::new();
    for path in paths {
        match sources(Path::new(path)) {
            Ok(found) => files.extend(found),
            Err(e) => {
                complain(&format!(
                    "erilaz: cannot read `{}`: {e}\n",
                    erilaz_core::escape_for_echo(path)
                ));
                return exit::USAGE;
            }
        }
    }
    for path in files {
        let name = path.to_string_lossy().into_owned();
        let shown = erilaz_core::escape_for_echo(&name);
        let bytes = match read_source(&path, MAX_SOURCE_BYTES) {
            Ok(bytes) => bytes,
            Err(e) => {
                complain(&format!("erilaz: cannot read `{shown}`: {e}\n"));
                return exit::USAGE;
            }
        };
        let text = match format_on_this_stack(&bytes, ascii) {
            Ok(text) => text,
            Err(d) => {
                report(
                    &SourceFile::new(&name, &String::from_utf8_lossy(&bytes)),
                    &[d],
                );
                code = exit::SOURCE;
                continue;
            }
        };
        if text.as_bytes() == bytes {
            continue;
        }
        if check {
            say(&format!("{shown}\n"));
            if code == exit::OK {
                code = exit::UNFORMATTED;
            }
        } else if let Err(e) = replace_source(&path, &text) {
            complain(&format!("erilaz: cannot write `{shown}`: {e}\n"));
            return exit::USAGE;
        }
    }
    code
}
