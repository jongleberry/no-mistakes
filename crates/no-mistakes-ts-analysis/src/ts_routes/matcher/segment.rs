pub(super) use super::segment_parse::{parse_defined_segment, parse_reference_segment};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(super) enum SegmentPiece<'a> {
    Literal(&'a str),
    Dynamic,
}

/// Returns `true` when `segment` contains a wildcard, converter, or dynamic parameter token.
pub fn is_dynamic_definition_segment(segment: &str) -> bool {
    segment == "*"
        || segment == "**"
        || (segment.contains('<') && segment.contains('>'))
        || parse_defined_segment(segment).is_some()
}

pub(super) fn matches_dynamic_segment(reference: &str, defined_parts: &[SegmentPiece<'_>]) -> bool {
    if reference.is_empty() {
        return false;
    }
    if let Some(ref_parts) = parse_reference_segment(reference) {
        return affixes_compatible(&ref_parts, defined_parts);
    }
    let mut failed = rustc_hash::FxHashSet::default();
    match_concrete(reference, defined_parts, &mut failed)
}

pub(super) fn converter_matches_dynamic(
    reference: &str,
    prefix: &str,
    suffix: &str,
    kind: &str,
) -> bool {
    let Some(ref_parts) = parse_reference_segment(reference) else {
        return false;
    };
    let (r_pre, r_suf) = outer_affixes(&ref_parts);
    if !(r_pre.starts_with(prefix) || prefix.starts_with(r_pre)) {
        return false;
    }
    if !(r_suf.ends_with(suffix) || suffix.ends_with(r_suf)) {
        return false;
    }
    let extra_pre = r_pre.strip_prefix(prefix).unwrap_or("");
    let extra_suf = r_suf.strip_suffix(suffix).unwrap_or("");
    extra_chars_valid(extra_pre, kind) && extra_chars_valid(extra_suf, kind)
}

pub(super) fn outer_affixes<'a>(parts: &[SegmentPiece<'a>]) -> (&'a str, &'a str) {
    let pre = match parts.first() {
        Some(SegmentPiece::Literal(lit)) => *lit,
        _ => "",
    };
    let suf = match parts.last() {
        Some(SegmentPiece::Literal(lit)) => *lit,
        _ => "",
    };
    (pre, suf)
}

pub(super) fn has_affix_or_converter(defined: &str) -> bool {
    if let Some((prefix, capture)) = defined.split_once('<') {
        if let Some((parameter, suffix)) = capture.split_once('>') {
            let kind = parameter.split_once(':').map_or("str", |(kind, _)| kind);
            return !prefix.is_empty() || !suffix.is_empty() || kind != "str";
        }
    }
    parse_defined_segment(defined).is_some_and(|parts| {
        let (pre, suf) = outer_affixes(&parts);
        !pre.is_empty() || !suf.is_empty()
    })
}

/// Returns the parent + literal prefix stem and literal suffix for a
/// non-catch-all dynamic route segment.
pub fn dynamic_route_variant(pattern: &str) -> Option<(&str, &str)> {
    use SegmentPiece::{Dynamic, Literal};
    let (parent, tail) = pattern.rsplit_once('/')?;
    if tail.ends_with(['*', '+', '?']) {
        return None;
    }
    let parts = parse_defined_segment(tail)?;
    let (prefix, suffix) = match parts.as_slice() {
        [Dynamic] => ("", ""),
        [Dynamic, Literal(end)] => ("", *end),
        [Literal(start), Dynamic] => (*start, ""),
        [Literal(start), Dynamic, Literal(end)] => (*start, *end),
        _ => return None,
    };
    Some((&pattern[..parent.len() + 1 + prefix.len()], suffix))
}

pub(super) fn is_uncertain_segment_match(reference: &str, defined: &str) -> bool {
    let Some(ref_parts) = parse_reference_segment(reference) else {
        return false;
    };
    let (r_pre, r_suf) = outer_affixes(&ref_parts);
    if let Some((prefix, capture)) = defined.split_once('<') {
        if let Some((parameter, suffix)) = capture.split_once('>') {
            let kind = parameter.split_once(':').map_or("str", |(kind, _)| kind);
            return !(r_pre.starts_with(prefix) && r_suf.ends_with(suffix)) || kind != "str";
        }
    }
    let Some(def_parts) = parse_defined_segment(defined) else {
        return false;
    };
    let (d_pre, d_suf) = outer_affixes(&def_parts);
    (!d_pre.is_empty() && !r_pre.starts_with(d_pre))
        || (!d_suf.is_empty() && !r_suf.ends_with(d_suf))
}

fn affixes_compatible(left: &[SegmentPiece<'_>], right: &[SegmentPiece<'_>]) -> bool {
    let (l_pre, l_suf) = outer_affixes(left);
    let (r_pre, r_suf) = outer_affixes(right);
    (l_pre.starts_with(r_pre) || r_pre.starts_with(l_pre))
        && (l_suf.ends_with(r_suf) || r_suf.ends_with(l_suf))
}

fn extra_chars_valid(extra: &str, kind: &str) -> bool {
    match kind {
        "int" => extra.bytes().all(|b| b.is_ascii_digit()),
        "slug" => extra
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
        "uuid" | "uuid-ci" => extra.bytes().all(|b| {
            (b.is_ascii_hexdigit() && (kind == "uuid-ci" || !b.is_ascii_uppercase())) || b == b'-'
        }),
        _ => true,
    }
}

fn match_concrete(
    text: &str,
    parts: &[SegmentPiece<'_>],
    failed: &mut rustc_hash::FxHashSet<(usize, usize)>,
) -> bool {
    match parts.split_first() {
        None => text.is_empty(),
        Some((SegmentPiece::Literal(lit), rest)) => text
            .strip_prefix(lit)
            .is_some_and(|tail| match_concrete(tail, rest, failed)),
        Some((SegmentPiece::Dynamic, rest)) => {
            let state = (text.len(), parts.len());
            if failed.contains(&state) {
                return false;
            }
            if rest.is_empty() {
                return !text.is_empty();
            }
            for (offset, ch) in text.char_indices() {
                let next = offset + ch.len_utf8();
                if match_concrete(&text[next..], rest, failed) {
                    return true;
                }
            }
            failed.insert(state);
            false
        }
    }
}
