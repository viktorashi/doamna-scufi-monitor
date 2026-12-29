#[cfg(test)]
#[path = "../../../src/ntfy_sdk_core.rs"]
mod ntfy_sdk;
#[cfg(test)]
#[path = "../../../src/pachet.rs"]
mod pachet;
#[cfg(test)]
#[path = "../../../src/retry_after.rs"]
mod retry_after;

#[cfg(test)]
mod tests {
    use super::{
        ntfy_sdk::{Notification, Priority},
        retry_after,
    };

    #[test]
    fn ntfy_priorities_use_the_official_numeric_wire_values() {
        for (priority, value, header) in [
            (Priority::Min, 1, "1"),
            (Priority::Low, 2, "2"),
            (Priority::Default, 3, "3"),
            (Priority::High, 4, "4"),
            (Priority::Max, 5, "5"),
        ] {
            assert_eq!(priority as u8, value);
            assert_eq!(priority.as_header_value(), header);
            let notification = Notification::new("test", priority);
            assert_eq!(notification.message(), "test");
            assert_eq!(notification.priority(), priority);
            assert_eq!(notification.priority_header(), ("Priority", header));
        }
        assert_eq!(Priority::default(), Priority::Default);
    }

    #[test]
    fn numeric_retry_after_is_bounded_and_invalid_values_are_ignored() {
        assert_eq!(retry_after::parse(b" 120 "), Some(120));
        assert_eq!(retry_after::parse(b"0"), Some(1));
        assert_eq!(retry_after::parse(b"99999999"), Some(30 * 24 * 60 * 60));
        assert_eq!(retry_after::parse(b"tomorrow"), None);
        assert_eq!(retry_after::parse(&[0xff]), None);
    }

    #[test]
    fn a_sealed_config_opens_only_with_both_keys_and_untouched() {
        use super::pachet::{Config, PLIC_MAX, deschide_config, sigileaza_config};
        let config = Config::noua("retea", "pa\"ro\\la", "http://ntfy.sh/topic_1").unwrap();
        let semnare = ed25519_dalek::SigningKey::from_bytes(&[1; 32]);
        let publica = semnare.verifying_key().to_bytes();
        let secret = [2; 32];
        let esp = x25519_dalek::PublicKey::from(&x25519_dalek::StaticSecret::from(secret));
        let mut plic = [0xff; PLIC_MAX];
        let n = sigileaza_config(&mut plic, 7, &config, esp.as_bytes(), &semnare, [3; 32]).unwrap();

        // The rest of a flash sector follows the envelope on the device.
        assert_eq!(deschide_config(&plic, &secret, &publica), Some((7, config)));
        assert_eq!(deschide_config(&plic, &[4; 32], &publica), None);
        assert_eq!(deschide_config(&plic, &secret, &[5; 32]), None);
        for i in [0, 4, 12, 46, n - 1] {
            let mut stricat = plic;
            stricat[i] ^= 1;
            assert_eq!(deschide_config(&stricat, &secret, &publica), None, "byte {i}");
        }
        assert_eq!(deschide_config(&plic[..n - 1], &secret, &publica), None);
    }

    #[test]
    fn a_manifest_verifies_only_with_the_release_key() {
        use super::pachet::Manifest;
        let semnare = ed25519_dalek::SigningKey::from_bytes(&[1; 32]);
        let publica = semnare.verifying_key().to_bytes();
        let manifest = Manifest { versiune: 9, marime: 100, amprenta: [6; 32] };
        let mut date = manifest.sigileaza(&semnare);
        assert_eq!(Manifest::deschide(&date, &publica), Some(manifest));
        date[5] ^= 1;
        assert_eq!(Manifest::deschide(&date, &publica), None);
    }
}

