use cpd_core::detect::merge_gapped_clones;
use cpd_core::models::CpdClone;

pub(super) fn joined_candidates(clones: &[CpdClone], max_gap_lines: usize) -> Vec<CpdClone> {
    let mut ordered = clones.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|&candidate| order_key(candidate));

    let mut joined = Vec::new();
    let mut chain = None;
    for candidate in ordered {
        if let Some(previous) = chain.take() {
            let mut pair = merge_gapped_clones(vec![previous, candidate.clone()], max_gap_lines);
            if pair.len() == 1 {
                let merged = pair.pop().expect("a merged pair has one candidate");
                joined.push(merged.clone());
                chain = Some(merged);
                continue;
            }
        }
        chain = Some(candidate.clone());
    }
    joined
}

fn order_key(candidate: &CpdClone) -> (&str, &str, &str, u32, u32) {
    (
        &candidate.format,
        &candidate.fragment_a.source_id,
        &candidate.fragment_b.source_id,
        candidate.fragment_a.range[0],
        candidate.fragment_b.range[0],
    )
}
