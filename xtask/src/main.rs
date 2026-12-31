//! Repo automation, run as `cargo xtask <command>` (see `[alias]` in `.cargo/config.toml`).

use std::env;
use std::process::{Command, ExitCode};

const USAGE: &str = "\
usage: cargo xtask tidy [--manifest-path <PATH>] [--host]

  tidy                  cargo fix, then nightly rustfmt, for one crate
    --manifest-path     crate to tidy (default: the firmware at ./Cargo.toml)
    --host              build for the host triple, for host-only crates";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("tidy") => tidy(&args[1..]),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn tidy(args: &[String]) -> ExitCode {
    let mut manifest = String::from("Cargo.toml");
    let mut host = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--manifest-path" => match rest.next() {
                Some(path) => manifest.clone_from(path),
                None => return usage_error("--manifest-path needs a value"),
            },
            "--host" => host = true,
            other => return usage_error(&format!("unknown argument `{other}`")),
        }
    }

    let cargo = env::var("CARGO").unwrap_or_else(|_| String::from("cargo"));

    let mut fix = Command::new(&cargo);
    fix.args(["fix", "--all-targets", "--allow-dirty", "--allow-staged", "--manifest-path", &manifest]);
    if host {
        fix.args(["--target", "host-tuple", "-Z", "build-std=std"]);
    }

    // rustfmt's import options are nightly-only, see rustfmt.toml.
    let mut fmt = Command::new("rustup");
    fmt.args(["run", "nightly", "cargo", "fmt", "--manifest-path", &manifest, "--all"]);

    if run(fix) && run(fmt) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn run(mut command: Command) -> bool {
    match command.status() {
        Ok(status) if status.success() => true,
        Ok(status) => {
            eprintln!("xtask: {command:?} exited with {status}");
            false
        }
        Err(err) => {
            eprintln!("xtask: could not run {command:?}: {err}");
            false
        }
    }
}

fn usage_error(message: &str) -> ExitCode {
    eprintln!("xtask: {message}\n\n{USAGE}");
    ExitCode::FAILURE
}
