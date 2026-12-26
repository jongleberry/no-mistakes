use crate::secret_references::{
    expression_end, has_disqualifying_prefix, quoted_end, static_access,
};

pub(super) fn references(text: &str, var: &str) -> bool {
    let mut rest = text;
    while let Some((_, body)) = rest.split_once("${{") {
        let Some(end) = expression_end(body) else {
            break;
        };
        if matches_variable(&body[..end], var) {
            return true;
        }
        rest = &body[end + 2..];
    }
    false
}

fn matches_variable(body: &str, var: &str) -> bool {
    let bytes = body.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if matches!(bytes[at], b'\'' | b'"') {
            at = quoted_end(bytes, at);
            continue;
        }
        if bytes[at..].starts_with(b"env")
            && !has_disqualifying_prefix(bytes, at)
            && static_access(body, at + 3, true).is_some_and(|(name, _)| name == var)
        {
            return true;
        }
        at += 1;
    }
    false
}
