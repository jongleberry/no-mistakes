fn opaque(value: Option<bool>) -> bool {
    let allowed = false;
    allowed && matches!(value, Some(flag) if flag)
}

fn neighbor() -> bool {
    true
}
