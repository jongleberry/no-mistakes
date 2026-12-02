use crate::codebase::rules::github_actions_download_integrity::words::expansion_char_end;

pub(super) fn split_dynamic_segments(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut chars_cache = None;
    let mut seg_start = 0;
    let mut i = 0;
    while i < text.len() {
        if let Some(end) = dynamic_span_end(text, i, &mut chars_cache) {
            parts.push(&text[seg_start..i]);
            i = end;
            seg_start = i;
        } else {
            i += 1;
        }
    }
    parts.push(&text[seg_start..]);
    parts
}

fn dynamic_span_end(
    text: &str,
    start: usize,
    chars_cache: &mut Option<(Vec<char>, Vec<usize>)>,
) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes[start] == b'`' {
        return Some(
            text[start + 1..]
                .find('`')
                .map_or(bytes.len(), |offset| start + 2 + offset),
        );
    }
    if bytes[start] != b'$' {
        return None;
    }
    let next = *bytes.get(start + 1)?;
    if next == b'{' && bytes.get(start + 2) == Some(&b'{') {
        return Some(
            crate::codebase::rules::github_actions_workflow_files::interpolated_expression_end(
                &text[start + 3..],
            )
            .map_or(bytes.len(), |offset| start + 5 + offset),
        );
    }
    if next == b'{' || next == b'(' {
        return Some(expansion_end_in(text, start, chars_cache));
    }
    if next.is_ascii_digit() {
        return Some(start + 2);
    }
    if next.is_ascii_alphanumeric() || next == b'_' {
        let len = bytes[start + 2..]
            .iter()
            .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_')
            .count();
        return Some(start + 2 + len);
    }
    matches!(next, b'@' | b'*' | b'#' | b'?' | b'-' | b'$' | b'!').then_some(start + 2)
}

fn expansion_end_in(
    text: &str,
    start: usize,
    chars_cache: &mut Option<(Vec<char>, Vec<usize>)>,
) -> usize {
    let (chars, offsets) = chars_cache.get_or_insert_with(|| {
        let mut chars = Vec::new();
        let mut offsets = Vec::new();
        for (byte_idx, ch) in text.char_indices() {
            offsets.push(byte_idx);
            chars.push(ch);
        }
        offsets.push(text.len());
        (chars, offsets)
    });
    let char_start = offsets.partition_point(|&offset| offset < start);
    let char_end = expansion_char_end(chars, char_start);
    offsets[char_end.min(chars.len())]
}
