use super::SourceToken;
use cpd_core::models::CpdClone;

/// A shared prefix after two adjacent copies can extend the first into the
/// second. Keep the longest disjoint prefix before checking lines or gaps.
pub(super) fn trim(matched: &mut CpdClone, sources: &[&[SourceToken]], min_tokens: usize) -> bool {
    let (a, b) = (&mut matched.fragment_a, &mut matched.fragment_b);
    if a.source_id != b.source_id {
        return true;
    }
    let distance = a.range[0].abs_diff(b.range[0]);
    if distance >= matched.token_count {
        return true;
    }
    if distance == 0 || (distance as usize) < min_tokens {
        return false;
    }
    let id = a
        .source_id
        .parse::<usize>()
        .expect("prepared source IDs are indexes");
    for span in [a, b] {
        span.range[1] = span.range[0] + distance - 1;
        span.end = sources[id][span.range[1] as usize].token.end.clone();
    }
    matched.token_count = distance;
    true
}
