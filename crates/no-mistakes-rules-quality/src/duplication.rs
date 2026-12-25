//! Configuration and findings for the token-based duplication rule.

mod options;

use no_mistakes_metrics::duplication::{detect_selected, CloneMatch, CloneSpan, DuplicationSource};
use no_mistakes_rule_kernel::baseline::{BaselineIndex, IndexedBaselineEntry};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use options::{CompiledDuplicationOptions, DuplicationRuleOptions};
use std::collections::BTreeMap;

pub const RULE_ID: &str = "duplication";

pub struct DuplicationFindings {
    pub active: Vec<(RuleFinding, [CloneSpan; 2])>,
    pub before_suppression: Vec<(RuleFinding, [CloneSpan; 2])>,
}

/// Called with each committed row or inline exception that names a clone, also one over its `max`.
pub type Used<'a> = &'a dyn Fn(&IndexedBaselineEntry);

pub fn evaluate(
    sources: &[DuplicationSource<'_>],
    options: &CompiledDuplicationOptions,
    baseline: &BaselineIndex,
    message: Option<&str>,
) -> DuplicationFindings {
    evaluate_audited(sources, options, baseline, message, None)
}

pub fn evaluate_audited(
    sources: &[DuplicationSource<'_>],
    options: &CompiledDuplicationOptions,
    baseline: &BaselineIndex,
    message: Option<&str>,
    used: Option<Used<'_>>,
) -> DuplicationFindings {
    let matches = eligible_matches(sources, options);
    let unfiltered = if sources.iter().any(|source| !source.suppressed.is_empty()) {
        let sources: Vec<_> = sources
            .iter()
            .map(|source| DuplicationSource {
                file: source.file,
                tokens: source.tokens,
                suppressed: &[],
            })
            .collect();
        eligible_matches(&sources, options)
    } else {
        Vec::new()
    };
    DuplicationFindings {
        active: findings_for_matches(&matches, &unfiltered, baseline, message, used),
        before_suppression: findings_for_matches(&unfiltered, &[], baseline, message, None),
    }
}

fn findings_for_matches(
    matches: &[CloneMatch],
    unfiltered: &[CloneMatch],
    baseline: &BaselineIndex,
    message: Option<&str>,
    used: Option<Used<'_>>,
) -> Vec<(RuleFinding, [CloneSpan; 2])> {
    let mut matches: Vec<_> = matches.iter().collect();
    let mut unfiltered: Vec<_> = unfiltered.iter().collect();
    matches.sort_by(|left, right| location(left).cmp(&location(right)));
    unfiltered.sort_by(|left, right| location(left).cmp(&location(right)));
    let mut occurrences = BTreeMap::new();
    let mut symbols = BTreeMap::new();
    for matched in unfiltered.iter().chain(&matches) {
        symbols.entry(location(matched)).or_insert_with(|| {
            let fingerprint = key(&matched.first, &matched.second);
            let ordinal = occurrences
                .entry((matched.first.file.as_str(), fingerprint.clone()))
                .or_insert(0usize);
            *ordinal += 1;
            if *ordinal == 1 {
                fingerprint
            } else {
                format!("{fingerprint}#{}", *ordinal)
            }
        });
    }

    let mut findings = Vec::new();
    for matched in &matches {
        let symbol = &symbols[&location(matched)];
        let first = &matched.first;
        let second = &matched.second;
        if let Some(saved) = baseline.get(&first.file, symbol) {
            if let Some(used) = used {
                used(saved);
            }
            if first.matched_lines.max(second.matched_lines) <= saved.entry.max {
                continue;
            }
        }
        let finding = RuleFinding {
            rule: RULE_ID.to_owned(),
            file: first.file.clone(),
            line: first.start_line as usize,
            message: with_message(message, format!(
                "duplicated code also appears at {}:{}–{} ({} matching tokens, {:.1}% similarity); extract a shared helper",
                second.file, second.start_line, second.end_line, matched.token_count, matched.similarity * 100.0
            )),
            import: None,
            target: Some(symbol.clone()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        };
        findings.push((finding, [first.clone(), second.clone()]));
    }
    findings
}

fn location(matched: &CloneMatch) -> (&str, &str, u32, u32, u32, u32) {
    (
        &matched.first.file,
        &matched.second.file,
        matched.first.start_offset,
        matched.second.start_offset,
        matched.first.end_offset,
        matched.second.end_offset,
    )
}

fn key(first: &CloneSpan, second: &CloneSpan) -> String {
    format!(
        "{}#{}:{}",
        second.file, first.fingerprint, second.fingerprint
    )
}

/// The other file of a finding's target, `<file>#<hash>:<hash>` with an optional `#<occurrence>`.
pub fn partner_file(target: &str) -> Option<&str> {
    let (mut file, mut hashes) = target.rsplit_once('#')?;
    if hashes.bytes().all(|byte| byte.is_ascii_digit()) {
        (file, hashes) = file.rsplit_once('#')?;
    }
    let (first, second) = hashes.split_once(':')?;
    let hex = |hash: &str| !hash.is_empty() && hash.bytes().all(|byte| byte.is_ascii_hexdigit());
    (hex(first) && hex(second)).then_some(file)
}

fn eligible_matches(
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

#[cfg(test)]
mod tests;
