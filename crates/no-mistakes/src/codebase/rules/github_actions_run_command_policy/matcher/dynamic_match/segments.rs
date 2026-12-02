pub(super) fn split_dynamic_segments(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut seg_start = 0;
    let mut i = 0;
    while i < text.len() {
        if let Some(end) = dynamic_span_end(text, i) {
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

fn delimited_end(bytes: &[u8], mut index: usize, close: u8) -> usize {
    let mut frames = vec![(close, 0u8)];
    while index < bytes.len() && !frames.is_empty() {
        let byte = bytes[index];
        let (frame_close, quote) = frames[frames.len() - 1];
        if quote != 0 {
            if quote == b'"' && byte == b'\\' && index + 1 < bytes.len() {
                index += 2;
                continue;
            }
            if quote == b'"' {
                if let Some(nested) = substitution_close(bytes, index) {
                    frames.push((nested, 0));
                    index += 2;
                    continue;
                }
            }
            if byte == quote {
                let last = frames.len() - 1;
                frames[last].1 = 0;
            }
            index += 1;
            continue;
        }
        if byte == b'\\' && index + 1 < bytes.len() {
            index += 2;
            continue;
        }
        if frame_close == b')'
            && byte == b'#'
            && index > 0
            && matches!(
                bytes[index - 1],
                b' ' | b'\t' | b'\n' | b'(' | b';' | b'&' | b'|'
            )
        {
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            continue;
        }
        if byte == b'\'' || byte == b'"' {
            let last = frames.len() - 1;
            frames[last].1 = byte;
            index += 1;
            continue;
        }
        if let Some(nested) = substitution_close(bytes, index) {
            frames.push((nested, 0));
            index += 2;
            continue;
        }
        if byte == frame_close {
            frames.pop();
            index += 1;
            continue;
        }
        if byte == opener_for(frame_close) {
            frames.push((frame_close, 0));
            index += 1;
            continue;
        }
        index += 1;
    }
    index
}

fn substitution_close(bytes: &[u8], index: usize) -> Option<u8> {
    if bytes.get(index) != Some(&b'$') {
        return None;
    }
    match bytes.get(index + 1) {
        Some(b'(') => Some(b')'),
        Some(b'{') => Some(b'}'),
        _ => None,
    }
}

fn opener_for(close: u8) -> u8 {
    if close == b')' {
        b'('
    } else {
        b'{'
    }
}

fn dynamic_span_end(text: &str, start: usize) -> Option<usize> {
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
        let close = if next == b'{' { b'}' } else { b')' };
        return Some(delimited_end(bytes, start + 2, close));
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
