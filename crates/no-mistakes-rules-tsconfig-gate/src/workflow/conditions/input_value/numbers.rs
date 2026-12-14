pub(super) fn string_equals(left: &str, right: &str) -> Option<bool> {
    if left.is_ascii() && right.is_ascii() {
        Some(left.eq_ignore_ascii_case(right))
    } else if left == right {
        Some(true)
    } else {
        None
    }
}

pub(in crate::workflow::conditions) fn expression_number(value: &str) -> Option<f64> {
    let value = strip_parentheses(value.trim());
    let (negative, unsigned) = value
        .strip_prefix('-')
        .map_or((false, value), |value| (true, value));
    if let Some(hex) = unsigned
        .strip_prefix("0x")
        .or_else(|| unsigned.strip_prefix("0X"))
    {
        let value = u64::from_str_radix(hex, 16).ok()? as f64;
        return Some(if negative { -value } else { value });
    }
    json_number(value)
}

pub(super) fn json_number(value: &str) -> Option<f64> {
    serde_json::from_str::<serde_json::Number>(value.trim())
        .ok()?
        .as_f64()
}

pub(super) fn strip_parentheses(mut value: &str) -> &str {
    while value.starts_with('(') && value.ends_with(')') {
        value = value[1..value.len() - 1].trim();
    }
    value
}
