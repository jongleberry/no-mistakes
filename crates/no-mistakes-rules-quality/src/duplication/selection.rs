use super::{CloneMatch, CloneSpan, CompiledDuplicationOptions, DuplicationSource};
use no_mistakes_metrics::duplication::detect_selected;
use std::collections::BTreeMap;

pub(super) fn eligible_matches(
    sources: &[DuplicationSource<'_>],
    options: &CompiledDuplicationOptions,
) -> Vec<CloneMatch> {
    detect_selected(
        sources,
        options.min_tokens,
        options.max_gap_lines,
        Some(&|matched| {
            [&matched.first, &matched.second].into_iter().all(|span| {
                let threshold = options.threshold_for(&span.file);
                span.matched_lines >= threshold.min_lines
                    && matched.similarity >= threshold.min_similarity
            })
        }),
        select_eligible,
    )
}

fn select_eligible(matches: Vec<CloneMatch>) -> Vec<CloneMatch> {
    let mut groups: BTreeMap<_, Vec<CloneMatch>> = BTreeMap::new();
    for matched in matches {
        groups
            .entry((matched.first.file.clone(), matched.second.file.clone()))
            .or_default()
            .push(matched);
    }
    let mut selected = Vec::new();
    for mut group in groups.into_values() {
        group.sort_by_key(|matched| {
            std::cmp::Reverse(
                u64::from(matched.first.end_offset - matched.first.start_offset)
                    + u64::from(matched.second.end_offset - matched.second.start_offset),
            )
        });
        let mut maximal: Vec<CloneMatch> = Vec::new();
        for matched in group {
            if !maximal.iter().any(|larger| {
                contains(&larger.first, &matched.first) && contains(&larger.second, &matched.second)
            }) {
                maximal.push(matched);
            }
        }
        selected.extend(maximal);
    }
    selected
}

fn contains(outer: &CloneSpan, inner: &CloneSpan) -> bool {
    outer.start_offset <= inner.start_offset && outer.end_offset >= inner.end_offset
}
