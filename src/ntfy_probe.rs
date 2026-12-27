use serde::Deserialize;

#[derive(Deserialize)]
struct TopicAuthorization {
    success: bool,
}

pub(crate) fn has_read_access(body: &[u8]) -> bool {
    matches!(
        serde_json_core::from_slice::<TopicAuthorization>(body),
        Ok((TopicAuthorization { success: true }, used))
            if body[used..].iter().all(u8::is_ascii_whitespace)
    )
}
