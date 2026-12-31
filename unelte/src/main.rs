//! Seals configs and firmware manifests. The signing seed comes on stdin and the
//! secrets from the environment, so none of them show up in process arguments.

#[path = "../../src/pachet.rs"]
#[allow(dead_code, reason = "opening is the firmware's half")]
mod pachet;

use std::{env, fs, io::Read};

use ed25519_dalek::SigningKey;
use sha2::{Digest, Sha256};

fn var(nume: &str) -> String {
    env::var(nume).unwrap_or_else(|_| panic!("{nume} is not set"))
}

fn hex32(text: &str) -> [u8; 32] {
    let text = text.trim();
    assert!(
        text.len() == 64 && text.is_ascii(),
        "expected 64 hex digits"
    );
    std::array::from_fn(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hex digit"))
}

fn main() {
    let mut samanta = [0; 32];
    std::io::stdin()
        .read_exact(&mut samanta)
        .expect("32-byte signing seed on stdin");
    let semnare = SigningKey::from_bytes(&samanta);

    let argumente: Vec<String> = env::args().skip(1).collect();
    match argumente.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["config", versiune, iesire] => {
            let config = pachet::Config::noua(
                &var("SSID"),
                &var("PASSWORD"),
                &var("NTFY_TOPIC_URL"),
                &env::var("SENTRY_DSN").unwrap_or_default(),
            )
            .expect("invalid SSID, PASSWORD, NTFY_TOPIC_URL (http://host/topic) or SENTRY_DSN");
            let mut efemera = [0; 32];
            getrandom::fill(&mut efemera).expect("system randomness");
            let mut plic = [0; pachet::PLIC_MAX];
            let lungime = pachet::sigileaza_config(
                &mut plic,
                versiune.parse().expect("numeric version"),
                &config,
                &hex32(&var("ESP_CONFIG_PUBKEY")),
                &semnare,
                efemera,
            )
            .expect("config too large");
            fs::write(iesire, &plic[..lungime]).expect("cannot write the config");
        }
        ["manifest", versiune, firmware, iesire] => {
            let imagine = fs::read(firmware).expect("cannot read the firmware");
            let manifest = pachet::Manifest {
                versiune: versiune.parse().expect("numeric version"),
                marime: imagine.len().try_into().expect("firmware size"),
                amprenta: Sha256::digest(&imagine).into(),
            };
            fs::write(iesire, manifest.sigileaza(&semnare)).expect("cannot write the manifest");
        }
        // Same signed format, over the source id instead of the image.
        ["sursa", versiune, sursa, iesire] => {
            let manifest = pachet::Manifest {
                versiune: versiune.parse().expect("numeric version"),
                marime: 0,
                amprenta: Sha256::digest(sursa).into(),
            };
            fs::write(iesire, manifest.sigileaza(&semnare)).expect("cannot write the source id");
        }
        _ => panic!(
            "usage: config <version> <out> | manifest <version> <firmware> <out> \
             | sursa <version> <id> <out>"
        ),
    }
}
