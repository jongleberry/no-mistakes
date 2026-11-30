fn opaque(value: Option<bool>) -> bool {
    let allowed = true;
    allowed && matches!(value, Some(flag) if flag)
}

fn neighbor() -> bool {
    false
}
