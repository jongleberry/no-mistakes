const MAX_BRACE_RANGE_ITEMS: u64 = 1024;

/// Expands numeric brace ranges (`{1..3}`, `{01..03}`, `{3..1}`, `{1..5..2}`)
/// into `{1,2,3}` alternation syntax while leaving escapes and character
/// classes untouched.
pub fn expand_brace_ranges(pattern: &str) -> String {
    let bytes = pattern.as_bytes();
    let mut out = String::with_capacity(pattern.len());
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                out.push('\\');
                i += 1;
                if let Some(ch) = pattern[i..].chars().next() {
                    out.push(ch);
                    i += ch.len_utf8();
                }
            }
            b'[' => {
                let start = i;
                i = skip_char_class(bytes, i);
                out.push_str(&pattern[start..i]);
            }
            b'{' => {
                if let Some((expanded, end)) = try_expand_range(pattern, i) {
                    out.push_str(&expanded);
                    i = end;
                } else {
                    out.push('{');
                    i += 1;
                }
            }
            _ => {
                let ch = pattern[i..].chars().next().expect("valid utf8 boundary");
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

fn skip_char_class(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    if i < bytes.len() && matches!(bytes[i], b'!' | b'^') {
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b']' {
        i += 1;
    }
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b']' {
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

fn try_expand_range(pattern: &str, open: usize) -> Option<(String, usize)> {
    let rest = &pattern[open + 1..];
    let close_rel = rest.find('}')?;
    let inner = &rest[..close_rel];
    if inner.contains(['{', ',', '/']) {
        return None;
    }
    let parts: Vec<&str> = inner.split("..").collect();
    if parts.len() != 2 && parts.len() != 3 {
        return None;
    }
    let start_str = parts[0];
    let end_str = parts[1];
    let start = parse_int(start_str)?;
    let end = parse_int(end_str)?;
    let step_abs = match parts.get(2) {
        Some(step_str) => {
            let step = parse_int(step_str)?;
            if step == 0 {
                return None;
            }
            step.unsigned_abs()
        }
        None => 1,
    };

    let diff = start.abs_diff(end);
    let count = (diff / step_abs).checked_add(1)?;
    if count > MAX_BRACE_RANGE_ITEMS {
        return None;
    }

    let pad_width = zero_pad_width(start_str).max(zero_pad_width(end_str));
    let ascending = start <= end;
    let mut values = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let delta = idx * step_abs;
        let value = if ascending {
            start.checked_add_unsigned(delta)?
        } else {
            start.checked_sub_unsigned(delta)?
        };
        values.push(format_value(value, pad_width));
    }

    let expanded = if values.len() == 1 {
        values.into_iter().next().unwrap()
    } else {
        format!("{{{}}}", values.join(","))
    };
    Some((expanded, open + 1 + close_rel + 1))
}

fn parse_int(raw: &str) -> Option<i64> {
    let digits = raw.strip_prefix('-').unwrap_or(raw);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse::<i64>().ok()
}

fn zero_pad_width(raw: &str) -> usize {
    let digits = raw.strip_prefix('-').unwrap_or(raw);
    if digits.len() > 1 && digits.starts_with('0') {
        digits.len()
    } else {
        0
    }
}

fn format_value(value: i64, pad_width: usize) -> String {
    if pad_width == 0 {
        return value.to_string();
    }
    if value < 0 {
        format!("-{:0width$}", value.unsigned_abs(), width = pad_width)
    } else {
        format!("{value:0pad_width$}")
    }
}
