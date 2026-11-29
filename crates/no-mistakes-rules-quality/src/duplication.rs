//! Configuration and findings for the token-based duplication rule.

mod options;

use no_mistakes_metrics::duplication::{detect, CloneMatch, CloneSpan, DuplicationSource};
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use options::{CompiledDuplicationOptions, DuplicationRuleOptions};
use std::collections::BTreeMap;

pub const RULE_ID: &str = "duplication";

pub fn evaluate(
    sources: &[DuplicationSource<'_>],
    options: &CompiledDuplicationOptions,
    baseline: &BaselineIndex,
    message: Option<&str>,
) -> Vec<(RuleFinding, [CloneSpan; 2])> {
    findings_for_matches(eligible_matches(sources, options), baseline, message)
}

fn findings_for_matches(
    mut matches: Vec<CloneMatch>,
    baseline: &BaselineIndex,
    message: Option<&str>,
) -> Vec<(RuleFinding, [CloneSpan; 2])> {
    matches.sort_by(|left, right| {
        (
            &left.first.file,
            &left.second.file,
            left.first.start_offset,
            left.second.start_offset,
        )
            .cmp(&(
                &right.first.file,
                &right.second.file,
                right.first.start_offset,
                right.second.start_offset,
            ))
    });
    let mut occurrences = BTreeMap::new();
    let mut findings = Vec::new();
    for matched in matches {
        let first = matched.first;
        let second = matched.second;
        let fingerprint = key(&first, &second);
        let ordinal = occurrences
            .entry((first.file.clone(), fingerprint.clone()))
            .or_insert(0usize);
        *ordinal += 1;
        let symbol = if *ordinal == 1 {
            fingerprint
        } else {
            format!("{fingerprint}#{}", *ordinal)
        };
        if baseline
            .get(&first.file, &symbol)
            .is_some_and(|saved| first.matched_lines.max(second.matched_lines) <= saved.entry.max)
        {
            continue;
        }
        let finding = RuleFinding {
            rule: RULE_ID.to_owned(),
            file: first.file.clone(),
            line: first.start_line as usize,
            message: message.map(str::to_owned).unwrap_or_else(|| format!(
                "duplicated code also appears at {}:{}–{} ({} matching tokens, {:.1}% similarity); extract a shared helper",
                second.file, second.start_line, second.end_line, matched.token_count, matched.similarity * 100.0
            )),
            import: None,
            target: Some(symbol),
            causes: Vec::new(),
        };
        findings.push((finding, [first, second]));
    }
    findings
}

fn key(first: &CloneSpan, second: &CloneSpan) -> String {
    format!(
        "{}#{}:{}",
        second.file, first.fingerprint, second.fingerprint
    )
}

fn eligible_matches(
    sources: &[DuplicationSource<'_>],
    options: &CompiledDuplicationOptions,
) -> Vec<CloneMatch> {
    let mut groups: BTreeMap<_, Vec<CloneMatch>> = BTreeMap::new();
    for matched in detect(sources, options.min_tokens, options.max_gap_lines) {
        if [&matched.first, &matched.second].into_iter().all(|span| {
            let threshold = options.threshold_for(&span.file);
            span.matched_lines >= threshold.min_lines
                && matched.similarity >= threshold.min_similarity
        }) {
            groups
                .entry((matched.first.file.clone(), matched.second.file.clone()))
                .or_default()
                .push(matched);
        }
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

#[cfg(test)]
mod tests;
