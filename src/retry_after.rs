/// Parse a numeric Retry-After value, bounded to keep timer arithmetic safe.
/// HTTP-date values are not supported because this device has no wall clock.
pub(crate) fn parse(value: &[u8]) -> Option<u64> {
    let seconds = core::str::from_utf8(value)
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
    Some(seconds.clamp(1, 30 * 24 * 60 * 60))
}
