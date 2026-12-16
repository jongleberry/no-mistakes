use super::SourceToken;
use cpd_core::detect::merge_gapped_clones;
use cpd_core::models::CpdClone;
use std::collections::BTreeMap;
#[cfg(test)]
mod tests;

pub(super) fn joined_candidates(
    clones: &[CpdClone],
    max_gap_lines: usize,
    renames: impl Fn(&CpdClone) -> Vec<(u64, u64)>,
    eligible: Option<&dyn Fn(&CpdClone) -> bool>,
) -> Vec<CpdClone> {
    let mut ordered = clones.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|&candidate| {
        (
            pair_key(candidate),
            candidate.fragment_a.range[0],
            candidate.fragment_b.range[0],
        )
    });

    let mut joined = Vec::new();
    for (index, &first) in ordered.iter().enumerate() {
        let mut chain = first.clone();
        let mut longest = None;
        let pairs = renames(first);
        let mut forward: BTreeMap<_, _> = pairs.iter().copied().collect();
        let mut reverse: BTreeMap<_, _> = pairs.into_iter().map(|(a, b)| (b, a)).collect();
        for &candidate in &ordered[index + 1..] {
            let gap_a = candidate
                .fragment_a
                .start
                .line
                .saturating_sub(chain.fragment_a.end.line.saturating_add(1));
            if pair_key(candidate) != pair_key(first) || gap_a as usize > max_gap_lines {
                break;
            }
            let mut pair =
                merge_gapped_clones(vec![chain.clone(), candidate.clone()], max_gap_lines);
            if pair.len() == 1 {
                let pairs = renames(candidate);
                if pairs.iter().any(|(a, b)| {
                    forward.get(a).is_some_and(|existing| existing != b)
                        || reverse.get(b).is_some_and(|existing| existing != a)
                }) {
                    continue;
                }
                forward.extend(pairs.iter().copied());
                reverse.extend(pairs.into_iter().map(|(a, b)| (b, a)));
                chain = pair.pop().expect("a merged pair has one candidate");
                if let Some(eligible) = eligible {
                    if eligible(&chain) {
                        longest = Some(chain.clone());
                    }
                } else {
                    joined.push(chain.clone());
                }
            }
        }
        joined.extend(longest);
    }
    joined
}

fn pair_key(candidate: &CpdClone) -> (&str, &str, &str) {
    (
        &candidate.format,
        &candidate.fragment_a.source_id,
        &candidate.fragment_b.source_id,
    )
}

pub(super) fn rename_pairs(candidate: &CpdClone, sources: &[&[SourceToken]]) -> Vec<(u64, u64)> {
    let tokens = |fragment: &cpd_core::models::Fragment| {
        let id = fragment
            .source_id
            .parse::<usize>()
            .expect("prepared source IDs are indexes");
        &sources[id][fragment.range[0] as usize..=fragment.range[1] as usize]
    };
    tokens(&candidate.fragment_a)
        .iter()
        .zip(tokens(&candidate.fragment_b))
        .filter_map(|(a, b)| {
            (a.token.name != 0 && b.token.name != 0).then_some((a.token.name, b.token.name))
        })
        .collect()
}
