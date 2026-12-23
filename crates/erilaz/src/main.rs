#![forbid(unsafe_code)]
//! The `erilaz` binary. All of it is in the library beside it.

fn main() {
    let args = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    std::process::exit(erilaz::main(args));
}
