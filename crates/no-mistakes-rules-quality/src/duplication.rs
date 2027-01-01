//! Configuration and findings for the token-based duplication rule.

mod groups;
mod options;
pub use groups::{clone_files, partner_file};

use no_mistakes_metrics::duplication::{CloneMatch, CloneSpan, DuplicationSource};
use no_mistakes_rule_kernel::baseline::{BaselineIndex, IndexedBaselineEntry};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use options::{CompiledDuplicationOptions, DuplicationRuleOptions};
use std::collections::BTreeMap;

pub const RULE_ID: &str = "duplication";

pub struct DuplicationFindings {
    pub active: Vec<(RuleFinding, Vec<CloneSpan>)>,
    pub before_suppression: Vec<(RuleFinding, Vec<CloneSpan>)>,
}

/// Called for each committed row or inline exception naming a clone, even over its `max`.
/// Groups covered by another rule are removed first and never mark an entry used.
pub type Used<'a> = &'a dyn Fn(&IndexedBaselineEntry);
/// Returns true when another rule already reports this exact clone group.
pub type Covered<'a> = &'a dyn Fn(&[CloneSpan]) -> bool;

pub fn evaluate(
    sources: &[DuplicationSource<'_>],
    options: &CompiledDuplicationOptions,
    baseline: &BaselineIndex,
    message: Option<&str>,
) -> DuplicationFindings {
    evaluate_audited_with_covered(sources, options, baseline, message, None, None)
}

pub fn evaluate_audited(
    sources: &[DuplicationSource<'_>],
    options: &CompiledDuplicationOptions,
    baseline: &BaselineIndex,
    message: Option<&str>,
    used: Option<Used<'_>>,
) -> DuplicationFindings {
    evaluate_audited_with_covered(sources, options, baseline, message, used, None)
}

pub fn evaluate_audited_with_covered(
    sources: &[DuplicationSource<'_>],
    options: &CompiledDuplicationOptions,
    baseline: &BaselineIndex,
    message: Option<&str>,
    used: Option<Used<'_>>,
    covered: Option<Covered<'_>>,
) -> DuplicationFindings {
    let matches = groups::filter_covered(eligible_matches(sources, options), covered);
    let unfiltered = if sources.iter().any(|source| !source.suppressed.is_empty()) {
        let sources: Vec<_> = sources
            .iter()
            .map(|s| DuplicationSource {
                file: s.file,
                tokens: s.tokens,
                suppressed: &[],
            })
            .collect();
        groups::filter_covered(eligible_matches(&sources, options), covered)
    } else {
        Vec::new()
    };
    DuplicationFindings {
        active: findings_for_matches(&matches, &unfiltered, baseline, message, used, covered),
        before_suppression: findings_for_matches(&unfiltered, &[], baseline, message, None, None),
    }
}

fn findings_for_matches(
    matches: &[CloneMatch],
    unfiltered: &[CloneMatch],
    baseline: &BaselineIndex,
    message: Option<&str>,
    used: Option<Used<'_>>,
    covered: Option<Covered<'_>>,
) -> Vec<(RuleFinding, Vec<CloneSpan>)> {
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

    // Keep honoring pair baselines written before grouped reporting.
    let visible = matches.iter().copied().filter(|matched| {
        let symbol = &symbols[&location(matched)];
        let Some(saved) = baseline.get(&matched.first.file, symbol) else {
            return true;
        };
        if let Some(used) = used {
            used(saved);
        }
        matched
            .first
            .matched_lines
            .max(matched.second.matched_lines)
            > saved.entry.max
    });
    let mut findings = Vec::new();
    let ordinals = std::cell::OnceCell::new();
    for group in groups::components(visible) {
        let spans = groups::members(&group);
        if covered.is_some_and(|covered| covered(&spans)) {
            continue;
        }
        let first = &spans[0];
        let (symbol, description) = if let [matched] = group.as_slice() {
            let second = &matched.second;
            let symbol = symbols[&location(matched)].clone();
            (symbol, format!(
                "duplicated code also appears at {}:{}–{} ({} matching tokens, {:.1}% similarity); extract a shared helper",
                second.file, second.start_line, second.end_line, matched.token_count, matched.similarity * 100.0
            ))
        } else {
            let symbol = ordinals
                .get_or_init(|| {
                    groups::Occurrences::new(unfiltered.iter().chain(&matches).copied())
                })
                .target(&spans);
            if let Some(saved) = baseline.get(&first.file, &symbol) {
                if let Some(used) = used {
                    used(saved);
                }
                if spans
                    .iter()
                    .all(|span| span.matched_lines <= saved.entry.max)
                {
                    continue;
                }
            }
            let copies = spans
                .iter()
                .map(|span| format!("{}:{}–{}", span.file, span.start_line, span.end_line))
                .collect::<Vec<_>>()
                .join(", ");
            (
                symbol,
                format!("duplicated code at {copies}; extract a shared helper"),
            )
        };
        let finding = RuleFinding {
            rule: RULE_ID.to_owned(),
            file: first.file.clone(),
            line: first.start_line as usize,
            message: with_message(message, description),
            import: None,
            target: Some(symbol),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        };
        findings.push((finding, spans));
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

mod selection;
use selection::eligible_matches;

#[cfg(test)]
mod tests;
