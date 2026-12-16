pub(in super::super) fn quoted_string_literal(value: &str) -> Option<String> {
    let quote = value.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let mut literal = String::new();
    let mut escaped = false;
    for ch in value[1..].chars() {
        if escaped {
            literal.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == quote {
            return Some(literal);
        }
        literal.push(ch);
    }
    None
}
