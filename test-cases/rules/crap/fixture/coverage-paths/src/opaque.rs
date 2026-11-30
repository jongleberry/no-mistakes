fn opaque(value: Option<bool>) -> bool {
    matches!(value, Some(flag) if flag)
}
