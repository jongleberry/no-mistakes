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
    let uncertain = ref_segs
        .iter()
        .zip(def_segs.iter())
        .any(|(r, d)| segment::is_uncertain_segment_match(r, d))
        || (ref_segs.contains(&"**")
            && def_segs.iter().any(|d| segment::has_affix_or_converter(d)));
    Some(if uncertain {
        MatchCertainty::Uncertain
    } else {
        MatchCertainty::Certain
    })
}
