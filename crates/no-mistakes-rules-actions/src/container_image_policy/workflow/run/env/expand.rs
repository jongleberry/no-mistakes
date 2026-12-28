//! Expansion of simple shell variables in Docker arguments.
use crate::docker_build_secrets::secret_expr::expr_close;
use rustc_hash::FxHashMap;

/// Replace simple `$NAME` and `${NAME}` shell variables. Every other dynamic
/// form, including an unset variable, makes the reference unreadable.
pub(in super::super) fn resolve_shell(
    text: &str,
    env: &FxHashMap<String, String>,
) -> Result<String, ()> {
    if !text.contains('$') {
        return Ok(text.to_owned());
    }
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'$' {
            let next = text[index..]
                .find('$')
                .map(|at| index + at)
                .unwrap_or(bytes.len());
            out.push_str(&text[index..next]);
            index = next;
            continue;
        }
        if text[index..].starts_with("${{") {
            let Some(close) = expr_close(&text[index + 3..]) else {
                return Err(());
            };
            let end = index + 3 + close + 2;
            out.push_str(&text[index..end]);
            index = end;
            continue;
        }
        let (name, end) = shell_variable(text, index).ok_or(())?;
        let Some(value) = env.get(name) else {
            return Err(());
        };
        if value.contains('`') || (value.contains('$') && !value.contains("${{")) {
            return Err(());
        }
        out.push_str(value);
        index = end;
    }
    Ok(out)
}

fn shell_variable(text: &str, dollar: usize) -> Option<(&str, usize)> {
    let rest = &text[dollar + 1..];
    if let Some(inner) = rest.strip_prefix('{') {
        let close = inner.find('}')?;
        let name = &inner[..close];
        return valid_name(name).then_some((name, dollar + close + 3));
    }
    let len = rest
        .char_indices()
        .take_while(|(index, ch)| {
            (*index == 0 && is_ident_start(*ch)) || (*index > 0 && is_ident_part(*ch))
        })
        .map(|(index, ch)| index + ch.len_utf8())
        .last()?;
    let name = &rest[..len];
    valid_name(name).then_some((name, dollar + 1 + len))
}

pub(in super::super) fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(is_ident_start) && chars.all(is_ident_part)
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic()
}

fn is_ident_part(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}
