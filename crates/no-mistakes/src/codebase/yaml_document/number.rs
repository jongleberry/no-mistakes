pub(super) fn is_yaml_number(text: &str) -> bool {
    if matches!(
        text,
        ".inf"
            | ".Inf"
            | ".INF"
            | "+.inf"
            | "+.Inf"
            | "+.INF"
            | "-.inf"
            | "-.Inf"
            | "-.INF"
            | ".nan"
            | ".NaN"
            | ".NAN"
    ) {
        return true;
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let radix = match unsigned.get(..2) {
        Some("0b") => Some(2),
        Some("0o") => Some(8),
        Some("0x") => Some(16),
        _ => None,
    };
    if let Some(radix) = radix {
        let digits = &unsigned[2..];
        return !digits.starts_with('+')
            && u128::from_str_radix(digits, radix).is_ok_and(|magnitude| {
                !text.starts_with('-') || magnitude <= i128::MIN.unsigned_abs()
            });
    }
    if unsigned.len() > 1
        && unsigned.starts_with('0')
        && unsigned.bytes().all(|byte| byte.is_ascii_digit())
    {
        return false;
    }
    let has_digit = unsigned.bytes().any(|byte| byte.is_ascii_digit());
    let valid_chars = unsigned
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-'));
    has_digit && valid_chars && text.parse::<f64>().is_ok_and(f64::is_finite)
}
