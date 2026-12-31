fn main() {
    linker_be_nice();
    check_xtensa_linker_available();
    firmware_version();
    firmware_source();
    // make sure linkall.x is the last linker script (otherwise might cause problems with flip-link)
    println!("cargo:rustc-link-arg=-Tlinkall.x");
}

/// What OTA orders by: the number of commits on main this build is based on, so
/// there is nothing to bump by hand and branch commits cannot outrank a release.
fn firmware_version() {
    println!("cargo:rerun-if-env-changed=FIRMWARE_VERSION");
    println!("cargo:rerun-if-changed=.git/logs/HEAD");
    let version = std::env::var("FIRMWARE_VERSION").unwrap_or_else(|_| {
        let base = output("git", &["merge-base", "HEAD", "origin/main"]);
        output("git", &["rev-list", "--count", &base])
    });
    println!("cargo:rustc-env=FIRMWARE_VERSION={version}");
}

/// What OTA compares to skip a release it already runs, see `mise-tasks/sursa`.
fn firmware_source() {
    for path in [
        ".cargo",
        "build.rs",
        "Cargo.lock",
        "Cargo.toml",
        "mise.toml",
        "mise-tasks/sursa",
        "src",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let source = output("mise-tasks/sursa", &[]);
    println!("cargo:rustc-env=FIRMWARE_SOURCE={source}");
}

fn output(program: &str, args: &[&str]) -> String {
    let run = std::process::Command::new(program)
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("cannot run {program}, build from a git clone: {error}"));
    assert!(run.status.success(), "{program} {args:?} failed");
    String::from_utf8_lossy(&run.stdout).trim().to_string()
}

#[cfg(unix)]
fn check_xtensa_linker_available() {
    use std::path::Path;

    println!("cargo:rerun-if-env-changed=PATH");

    let target = std::env::var("TARGET").unwrap_or_default();
    println!(
        "cargo:rerun-if-env-changed={}",
        cargo_linker_env_var(&target)
    );

    let linker = xtensa_linker(&target);

    let error = match std::process::Command::new(&linker)
        .arg("--version")
        .output()
    {
        Ok(_) => return,
        Err(error) => error,
    };

    let thisfile = file!();
    let export_file = format!("{thisfile}/export-esp.sh");
    if !Path::new(&export_file).exists() {
        panic!("Ar trebui sa fie export-esp.sh langa fisieru asta!")
    }

    panic!(
        "Xtensa linker `{linker}` was not found in PATH or could not be executed: {error}.\n\n\
         Xtensa targets on Unix require espup's environment export file to be sourced before building.\n\
         Try: `source {export_file}`\n\n\
         If the export file does not exist, run `espup install` first.\n\
         For more details, see:\n\
         https://github.com/esp-rs/espup?tab=readme-ov-file#environment-variables-setup"
    );
}

#[cfg(not(unix))]
fn check_xtensa_linker_available() {}

#[cfg(unix)]
fn xtensa_linker(target: &str) -> String {
    if let Some(linker) = cargo_configured_linker(target) {
        return linker;
    }

    target
        .strip_prefix("xtensa-")
        .and_then(|target| target.strip_suffix("-none-elf"))
        .map(|chip| format!("xtensa-{chip}-elf-gcc"))
        .unwrap_or_else(|| "xtensa-esp32-elf-gcc".to_string())
}

#[cfg(unix)]
fn cargo_configured_linker(target: &str) -> Option<String> {
    std::env::var(cargo_linker_env_var(target)).ok()
}

#[cfg(unix)]
fn cargo_linker_env_var(target: &str) -> String {
    let target = target.replace('-', "_").to_ascii_uppercase();
    format!("CARGO_TARGET_{target}_LINKER")
}

fn linker_be_nice() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        let kind = &args[1];
        let what = args.get(2).map(String::as_str).unwrap_or_default();

        match kind.as_str() {
            "undefined-symbol" => match what {
                what if what.starts_with("_defmt_") => {
                    eprintln!();
                    eprintln!(
                        "💡 `defmt` not found - make sure `defmt.x` is added as a linker script and you have included `use defmt_rtt as _;`"
                    );
                    eprintln!();
                }
                "_stack_start" => {
                    eprintln!();
                    eprintln!("💡 Is the linker script `linkall.x` missing?");
                    eprintln!();
                }
                what if what.starts_with("esp_rtos_") => {
                    eprintln!();
                    eprintln!(
                        "💡 `esp-radio` has no scheduler enabled. Make sure you have initialized `esp-rtos` or provided an external scheduler."
                    );
                    eprintln!();
                }
                "embedded_test_linker_file_not_added_to_rustflags" => {
                    eprintln!();
                    eprintln!(
                        "💡 `embedded-test` not found - make sure `embedded-test.x` is added as a linker script for tests"
                    );
                    eprintln!();
                }
                "free"
                | "malloc"
                | "calloc"
                | "get_free_internal_heap_size"
                | "malloc_internal"
                | "realloc_internal"
                | "calloc_internal"
                | "free_internal" => {
                    eprintln!();
                    eprintln!(
                        "💡 Did you forget the `esp-alloc` dependency or didn't enable the `compat` feature on it?"
                    );
                    eprintln!();
                }
                _ => (),
            },
            // we don't have anything helpful for "missing-lib" yet
            _ => {
                std::process::exit(1);
            }
        }

        std::process::exit(0);
    }

    println!(
        "cargo:rustc-link-arg=-Wl,--error-handling-script={}",
        std::env::current_exe().unwrap().display()
    );
}
