pub fn first(value: &str, flag: bool) -> Option<&'static str> {
    tracing::info!(value = %value);
    if flag {
        return None;
    }
    Some("first")
}

pub fn second(value: &str, flag: bool) -> Option<&'static str> {
    tracing::info!(value = %value);
    if flag {
        return None;
    }
    Some("second")
}
