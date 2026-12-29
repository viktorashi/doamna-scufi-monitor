#[cfg(test)]
#[path = "../../../src/ntfy_probe.rs"]
mod ntfy_probe;
#[cfg(test)]
#[path = "../../../src/ntfy_sdk_core.rs"]
mod ntfy_sdk;
#[cfg(test)]
#[path = "../../../src/retry_after.rs"]
mod retry_after;

#[cfg(test)]
mod tests {
    use super::{
        ntfy_probe,
        ntfy_sdk::{self, Notification, Priority},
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
        assert_eq!(ntfy_sdk::AUTH_PATH, "/auth");
        assert_eq!(
            ntfy_sdk::MAX_TOPIC_URL_LEN + ntfy_sdk::AUTH_PATH.len(),
            ntfy_sdk::AUTH_URL_CAPACITY
        );
        assert_eq!(ntfy_sdk::MAX_TOPIC_LEN, 64);
    }

    #[test]
    fn topic_probe_accepts_only_valid_success_response() {
        assert!(ntfy_probe::has_read_access(b"{\"success\":true}\n"));
        assert!(!ntfy_probe::has_read_access(b"{\"success\":false}"));
        assert!(!ntfy_probe::has_read_access(
            b"<html>not an ntfy response</html>"
        ));
        assert!(!ntfy_probe::has_read_access(b"{\"success\":true}garbage"));
        assert!(!ntfy_probe::has_read_access(b"{}"));
    }

    #[test]
    fn numeric_retry_after_is_bounded_and_invalid_values_are_ignored() {
        assert_eq!(retry_after::parse(b" 120 "), Some(120));
        assert_eq!(retry_after::parse(b"0"), Some(1));
        assert_eq!(retry_after::parse(b"99999999"), Some(30 * 24 * 60 * 60));
        assert_eq!(retry_after::parse(b"tomorrow"), None);
        assert_eq!(retry_after::parse(&[0xff]), None);
    }
}
