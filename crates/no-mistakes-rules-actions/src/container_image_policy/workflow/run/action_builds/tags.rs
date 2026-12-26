//! Tag lists written in `docker/build-push-action` inputs.

use crate::docker_build_secrets::secret_expr::expr_close;

pub(super) fn split_tags(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut tags = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index..].starts_with(b"${{") {
            if let Some(close) = expr_close(&text[index + 3..]) {
                index += 3 + close + 2;
                continue;
            }
        }
        if matches!(bytes[index], b',' | b'\n' | b'\r') {
            push_tag(&text[start..index], &mut tags);
            start = index + 1;
        }
        index += 1;
    }
    push_tag(&text[start..], &mut tags);
    tags
}

fn push_tag(tag: &str, tags: &mut Vec<String>) {
    let tag = tag.trim();
    if !tag.is_empty() {
        tags.push(tag.to_owned());
    }
}
