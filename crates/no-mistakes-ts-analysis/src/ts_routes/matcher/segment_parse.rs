use super::segment::SegmentPiece;

/// Parses a route-definition segment into literal and dynamic pieces.
/// Returns `None` if the segment is purely static.
pub(super) fn parse_defined_segment(segment: &str) -> Option<Vec<SegmentPiece<'_>>> {
    let bytes = segment.as_bytes();
    let mut pieces = Vec::new();
    let mut lit_start = 0;
    let mut i = 0;
    let mut has_dynamic = false;
    while i < bytes.len() {
        let next_end = match bytes[i] {
            b':' => consume_colon_param(bytes, i),
            b'{' => consume_balanced(bytes, i, b'{', b'}').filter(|&end| end > i + 2),
            _ => None,
        };
        if let Some(end) = next_end {
            if i > lit_start {
                pieces.push(SegmentPiece::Literal(&segment[lit_start..i]));
            }
            if !matches!(pieces.last(), Some(SegmentPiece::Dynamic)) {
                pieces.push(SegmentPiece::Dynamic);
            }
            has_dynamic = true;
            i = end;
            lit_start = end;
        } else {
            i += 1;
        }
    }
    if !has_dynamic {
        return None;
    }
    if lit_start < bytes.len() {
        pieces.push(SegmentPiece::Literal(&segment[lit_start..]));
    }
    Some(pieces)
}

/// Parses a client-reference segment into literal and unknown-interpolation pieces.
/// Returns `None` if the reference segment is concrete.
pub(super) fn parse_reference_segment(reference: &str) -> Option<Vec<SegmentPiece<'_>>> {
    if reference == "*" {
        return Some(vec![SegmentPiece::Dynamic]);
    }
    if reference.starts_with(':')
        && reference.len() > 1
        && reference[1..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Some(vec![SegmentPiece::Dynamic]);
    }
    let bytes = reference.as_bytes();
    let mut pieces = Vec::new();
    let mut lit_start = 0;
    let mut i = 0;
    let mut has_dynamic = false;
    while i < bytes.len() {
        let token_len = if reference[i..].starts_with(":param")
            && bytes
                .get(i + 6)
                .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_')
        {
            Some(6)
        } else if bytes[i] == b'*' {
            Some(1)
        } else {
            None
        };
        if let Some(len) = token_len {
            if i > lit_start {
                pieces.push(SegmentPiece::Literal(&reference[lit_start..i]));
            }
            if !matches!(pieces.last(), Some(SegmentPiece::Dynamic)) {
                pieces.push(SegmentPiece::Dynamic);
            }
            has_dynamic = true;
            i += len;
            lit_start = i;
        } else {
            i += 1;
        }
    }
    if !has_dynamic {
        return None;
    }
    if lit_start < bytes.len() {
        pieces.push(SegmentPiece::Literal(&reference[lit_start..]));
    }
    Some(pieces)
}

fn consume_colon_param(bytes: &[u8], start: usize) -> Option<usize> {
    let first = *bytes.get(start + 1)?;
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return None;
    }
    let mut i = start + 2;
    while bytes
        .get(i)
        .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
    {
        i += 1;
    }
    if let Some(&delim) = bytes.get(i) {
        if delim == b'{' {
            i = consume_balanced(bytes, i, b'{', b'}')?;
        } else if delim == b'(' {
            i = consume_balanced(bytes, i, b'(', b')')?;
        }
    }
    if i + 1 == bytes.len() && matches!(bytes.get(i), Some(b'?' | b'*' | b'+')) {
        i += 1;
    }
    Some(i)
}

fn consume_balanced(bytes: &[u8], start: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' {
            i += 2;
            continue;
        }
        if b == open {
            depth += 1;
        } else if b == close {
            depth -= 1;
            if depth == 0 {
                return Some(i + 1);
            }
        }
        i += 1;
    }
    None
}
