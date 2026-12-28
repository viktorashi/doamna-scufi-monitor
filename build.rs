fn main() {
    linker_be_nice();
    load_build_env();
    check_xtensa_linker_available();
    // make sure linkall.x is the last linker script (otherwise might cause problems with flip-link)
    println!("cargo:rustc-link-arg=-Tlinkall.x");
}

/// Load only firmware configuration from the project-local .env. Values in
/// the file win over stale shell variables; the environment remains a fallback.
fn load_build_env() {
    const KEYS: [&str; 3] = ["SSID", "PASSWORD", "NTFY_TOPIC_URL"];
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".env");
    println!("cargo:rerun-if-changed={}", path.display());
    for key in KEYS {
        println!("cargo:rerun-if-env-changed={key}");
    }

    let mut file_values: [Option<String>; 3] = [None, None, None];
    match dotenvy::from_path_iter(&path) {
        Ok(entries) => {
            for entry in entries {
                // dotenvy errors can contain the original line, including secrets.
                let (key, value) = entry.unwrap_or_else(|_| panic!("Invalid .env syntax"));
                if let Some(index) = KEYS.iter().position(|candidate| *candidate == key) {
                    file_values[index] = Some(value);
                }
            }
        }
        Err(error) if error.not_found() => {}
        Err(_) => panic!("Could not read the project .env file"),
    }

    for (key, file_value) in KEYS.into_iter().zip(file_values) {
        let value = match file_value {
            Some(value) => Some(value),
            None => match std::env::var(key) {
                Ok(value) => Some(value),
                Err(std::env::VarError::NotPresent) => None,
                Err(std::env::VarError::NotUnicode(_)) => panic!("{key} must be UTF-8"),
            },
        };
        if let Some(value) = value {
            // Cargo's build-script protocol is line-oriented.
            assert!(!value.contains(['\n', '\r']), "{key} must be a single line");
            println!("cargo:rustc-env={key}={value}");
        }
    }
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
