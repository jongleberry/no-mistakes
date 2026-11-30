use super::joined_candidates;
use cpd_core::models::CpdClone;

#[test]
fn joins_later_match_after_an_incompatible_candidate() {
    let candidates: Vec<CpdClone> = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/metrics/duplication/interleaved-gap-candidates.json"
    )))
    .unwrap();

    let min_lines = 3;
    let clears_line_threshold = |clone: &CpdClone| {
        clone.fragment_a.end.line - clone.fragment_a.start.line + 1 - clone.unmatched_lines[0]
            >= min_lines
            && clone.fragment_b.end.line - clone.fragment_b.start.line + 1
                - clone.unmatched_lines[1]
                >= min_lines
    };
    assert_eq!(candidates.len(), 3);
    assert!(!candidates.iter().any(clears_line_threshold));
    let joined = joined_candidates(&candidates, 1, |_| Vec::new(), None);
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0].fragment_a.range, [0, 25]);
    assert_eq!(joined[0].fragment_b.range, [100, 125]);
    assert_eq!(joined[0].unmatched_lines, [1, 1]);
    assert!(clears_line_threshold(&joined[0]));
}

#[test]
fn a_gap_join_requires_consistent_renames_across_fragments() {
    let (candidates, names): (Vec<CpdClone>, Vec<Vec<(u64, u64)>>) =
        serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/metrics/duplication/gap-rename-candidates.json"
        )))
        .unwrap();
    let joined = joined_candidates(
        &candidates,
        1,
        |candidate| {
            let index = candidates
                .iter()
                .position(|entry| entry.fragment_a.range == candidate.fragment_a.range)
                .unwrap();
            names[index].clone()
        },
        None,
    );
    assert!(joined.is_empty());
}
