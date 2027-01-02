use super::segment::{parse_defined_segment, parse_reference_segment, SegmentPiece};

/// Treat an open-ended interpolation as intending the plain route when
/// both variants are available and the plain one can serve this request.
pub fn prefer_plain_siblings<T>(
    request: &str,
    matches: &mut Vec<T>,
    pattern: impl Fn(&T) -> &str,
    can_serve: impl Fn(&T) -> bool,
) {
    if matches.len() < 2 {
        return;
    }
    let path = request.split(['?', '#']).next().unwrap_or_default();
    let tail = path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    if !parse_reference_segment(tail)
        .is_some_and(|parts| parts.last() == Some(&SegmentPiece::Dynamic))
    {
        return;
    }
    let plain: rustc_hash::FxHashSet<_> = matches
        .iter()
        .filter(|item| can_serve(item))
        .filter_map(|item| {
            let (stem, suffix) = variant(pattern(item))?;
            suffix.is_empty().then(|| stem.to_owned())
        })
        .collect();
    matches.retain(|item| {
        variant(pattern(item))
            .is_none_or(|(stem, suffix)| suffix.is_empty() || !plain.contains(stem))
    });
}

// Compare the parent and literal prefix, ignoring parameter names.
// A catch-all can consume extra segments and is not a plain sibling.
pub fn variant(pattern: &str) -> Option<(&str, &str)> {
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
