use super::{matches, segment};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum MatchCertainty {
    Certain,
    Uncertain,
}

/// Returns whether `reference` matches `defined_pattern` and whether the match
/// depends on an unknown dynamic interpolation establishing fixed affixes or
/// converter constraints.
pub fn match_certainty(reference: &str, defined_pattern: &str) -> Option<MatchCertainty> {
    if !matches(reference, defined_pattern) {
        return None;
    }
    let ref_path = reference
        .split('?')
        .next()
        .unwrap_or(reference)
        .split('#')
        .next()
        .unwrap_or(reference);
    let ref_path = if ref_path.len() > 1 && ref_path.ends_with('/') {
        &ref_path[..ref_path.len() - 1]
    } else {
        ref_path
    };
    let ref_segs: Vec<&str> = ref_path.split('/').collect();
    let def_segs: Vec<&str> = defined_pattern.split('/').collect();
    let def_shift = def_segs
        .iter()
        .position(|d| super::is_optional(d) || *d == "**" || d.contains("<path:"));
    let ref_shift = ref_segs.iter().position(|r| *r == "**");
    let shift_at = match (def_shift, ref_shift) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    let fixed_len = shift_at.unwrap_or(ref_segs.len().min(def_segs.len()));
    let prefix_uncertain = ref_segs
        .iter()
        .zip(def_segs.iter())
        .take(fixed_len)
        .any(|(r, d)| segment::is_uncertain_segment_match(r, d));
    let shifted_uncertain = shift_at.is_some_and(|idx| {
        let ref_tail = ref_segs.get(idx..).unwrap_or(&[]);
        let def_tail = def_segs.get(idx..).unwrap_or(&[]);
        ref_tail
            .iter()
            .any(|r| *r == "**" || segment::parse_reference_segment(r).is_some())
            && def_tail.iter().any(|d| segment::has_affix_or_converter(d))
    });
    let uncertain = prefix_uncertain || shifted_uncertain;
    Some(if uncertain {
        MatchCertainty::Uncertain
    } else {
        MatchCertainty::Certain
    })
}

/// Returns `true` when a navigation reference should drop an uncertain non-page
/// route match because a configured page already matches the path with certainty.
pub fn navigation_suppressed_by_certain_page(
    kind: crate::ts_routes::refs::RouteRefKind,
    has_certain_page: bool,
    is_page: bool,
    certainty: MatchCertainty,
) -> bool {
    kind == crate::ts_routes::refs::RouteRefKind::Navigation
        && has_certain_page
        && !is_page
        && certainty == MatchCertainty::Uncertain
}
