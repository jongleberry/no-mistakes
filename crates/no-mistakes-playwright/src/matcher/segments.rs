#[path = "inline.rs"]
mod inline;
pub use inline::has_inline_param;
pub(in crate::matcher) use inline::{inline_segment_can_match, inline_segment_matches, literal_eq};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MatchSpecificity {
    pub scores: Vec<u8>,
    pub non_skipped_rank: u16,
}

pub(super) fn is_optional_param(segment: &str) -> bool {
    segment.len() > 2 && segment.starts_with(':') && segment.ends_with('?')
}

pub(super) fn needs_general_match<S: AsRef<str>>(pattern: &[S]) -> bool {
    pattern.iter().enumerate().any(|(i, s)| {
        let s = s.as_ref();
        is_optional_param(s)
            || has_inline_param(s)
            || (s == "**" && i + 1 < pattern.len())
            || s.contains('%')
    })
}

pub(super) fn match_specificity_general<S: AsRef<str>>(
    reference: &[&str],
    pattern: &[S],
) -> Option<MatchSpecificity> {
    let mut scores = vec![0u8; reference.len()];
    let mut best: Option<MatchSpecificity> = None;
    let mut dead = vec![false; (reference.len() + 1) * (pattern.len() + 1)];
    dfs_spec(
        reference,
        pattern,
        0,
        0,
        1000,
        &mut scores,
        &mut best,
        &mut dead,
    );
    best
}

#[expect(clippy::too_many_arguments, reason = "Internal DFS state")]
fn dfs_spec<S: AsRef<str>>(
    reference: &[&str],
    pattern: &[S],
    ri: usize,
    pi: usize,
    rank: u16,
    scores: &mut [u8],
    best: &mut Option<MatchSpecificity>,
    dead: &mut [bool],
) -> bool {
    if pi == pattern.len() {
        if ri == reference.len() {
            let mut full = scores.to_vec();
            full.push(5);
            let candidate = MatchSpecificity {
                scores: full,
                non_skipped_rank: rank,
            };
            if best.as_ref().is_none_or(|b| candidate > *b) {
                *best = Some(candidate);
            }
            return true;
        }
        return false;
    }
    let key = ri * (pattern.len() + 1) + pi;
    if dead[key] {
        return false;
    }
    let def_seg = pattern[pi].as_ref();
    let mut found = false;
    if def_seg == "**" {
        if ri < reference.len() && !reference[ri].is_empty() {
            scores[ri] = 0;
            found |= dfs_spec(reference, pattern, ri + 1, pi, rank, scores, best, dead);
            found |= dfs_spec(reference, pattern, ri + 1, pi + 1, rank, scores, best, dead);
        }
        found |= dfs_spec(
            reference,
            pattern,
            ri,
            pi + 1,
            rank.saturating_sub(2),
            scores,
            best,
            dead,
        );
    } else if def_seg == "*" {
        if ri < reference.len() && !reference[ri].is_empty() {
            scores[ri] = 1;
            found |= dfs_spec(reference, pattern, ri + 1, pi + 1, rank, scores, best, dead);
            found |= dfs_spec(reference, pattern, ri + 1, pi, rank, scores, best, dead);
        }
    } else if is_optional_param(def_seg) {
        if ri < reference.len() && !reference[ri].is_empty() {
            scores[ri] = 2;
            found |= dfs_spec(reference, pattern, ri + 1, pi + 1, rank, scores, best, dead);
        }
        found |= dfs_spec(
            reference,
            pattern,
            ri,
            pi + 1,
            rank.saturating_sub(1),
            scores,
            best,
            dead,
        );
    } else if ri < reference.len() && !reference[ri].is_empty() {
        let ref_seg = reference[ri];
        let score = if def_seg.starts_with(':') {
            Some(2)
        } else if has_inline_param(def_seg) {
            inline_segment_matches(ref_seg, def_seg).then_some(3)
        } else {
            (!ref_seg.contains("${") && literal_eq(ref_seg, def_seg)).then_some(4)
        };
        if let Some(s) = score {
            scores[ri] = s;
            found |= dfs_spec(reference, pattern, ri + 1, pi + 1, rank, scores, best, dead);
        }
    }
    if !found {
        dead[key] = true;
    }
    found
}

pub(super) fn can_match_general<S: AsRef<str>>(
    reference: &[&str],
    pattern: &[S],
    ri: usize,
    pi: usize,
) -> bool {
    if ri == reference.len() {
        return pattern[pi..]
            .iter()
            .all(|seg| seg.as_ref() == "**" || is_optional_param(seg.as_ref()));
    }
    let Some(def_seg) = pattern.get(pi).map(AsRef::as_ref) else {
        return false;
    };
    if def_seg == "**" {
        return can_match_general(reference, pattern, ri, pi + 1)
            || can_match_general(reference, pattern, ri + 1, pi);
    }
    if def_seg == "*" {
        return can_match_general(reference, pattern, ri + 1, pi + 1)
            || can_match_general(reference, pattern, ri + 1, pi);
    }
    if is_optional_param(def_seg) {
        return can_match_general(reference, pattern, ri, pi + 1)
            || can_match_general(reference, pattern, ri + 1, pi + 1);
    }
    let ref_seg = reference[ri];
    let is_param = def_seg.starts_with(':');
    let is_inline = has_inline_param(def_seg);
    match ref_seg.split_once("${") {
        Some(("", rest)) if rest.ends_with('}') && !rest.contains("${") => {
            can_match_general(reference, pattern, ri + 1, pi + 1)
        }
        Some((known, _)) => {
            if is_param {
                true
            } else if is_inline {
                (inline_segment_can_match(ref_seg, def_seg)
                    && can_match_general(reference, pattern, ri + 1, pi + 1))
                    || (pi + 1 < pattern.len()
                        && inline_segment_can_match(&format!("{known}${{}}"), def_seg))
            } else {
                def_seg.starts_with(known)
            }
        }
        None => {
            let matched = if is_inline {
                inline_segment_matches(ref_seg, def_seg)
            } else {
                is_param || literal_eq(ref_seg, def_seg)
            };
            matched && can_match_general(reference, pattern, ri + 1, pi + 1)
        }
    }
}
