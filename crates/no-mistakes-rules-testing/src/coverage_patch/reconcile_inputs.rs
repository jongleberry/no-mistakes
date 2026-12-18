use super::v8_reconcile::CandidateLines;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::coverage_patch::{FileCoverage, PatchCoverage, RULE_ID, TARGET};
use std::collections::{BTreeMap, BTreeSet};

/// Returns candidate lines whose merged count is zero and that were omitted
/// by at least one shard with positive execution hits elsewhere in `file`.
pub fn shards_omitting_zero_lines<'a>(
    coverage: &'a PatchCoverage,
    file: &str,
    added: &BTreeSet<u32>,
) -> CandidateLines<'a> {
    let mut out = BTreeMap::new();
    if coverage.shards().len() < 2 {
        return out;
    }
    let Some(record) = coverage.line_hits(file) else {
        return out;
    };
    for &line in added {
        if record.get(&line).copied() != Some(0) {
            continue;
        }
        let omitting: Vec<&BTreeMap<u32, u64>> = coverage
            .shards()
            .iter()
            .filter_map(|shard| {
                let lines = shard.get(file)?;
                (!lines.contains_key(&line) && lines.values().any(|&hits| hits > 0))
                    .then_some(lines)
            })
            .collect();
        if !omitting.is_empty() {
            out.insert(line, omitting);
        }
    }
    out
}

pub fn unavailable(file: &str, line: usize, message: &str) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line,
        message: message.to_owned(),
        import: None,
        target: Some("unanalyzable".to_owned()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

/// Combine hit counts, reconciled lines, baseline allowances and suppression decisions.
pub fn measure<'a>(
    coverage: &PatchCoverage,
    file: &'a str,
    added: &BTreeSet<u32>,
    reconciled: &BTreeSet<u32>,
    baseline: &BaselineIndex,
    is_excused: impl Fn(u32) -> bool,
) -> Option<FileCoverage<'a>> {
    let hits_by_line = coverage.line_hits(file)?;
    let allowance_entry = baseline.get(file, TARGET);
    let allowance = allowance_entry.map_or(0, |e| e.entry.max as usize);
    let auditable = allowance_entry
        .is_none_or(|e| e.source == no_mistakes_rule_kernel::baseline::BaselineSource::Inline);
    let mut covered = 0;
    let mut missed = Vec::new();
    let mut excused = Vec::new();
    for &line in added {
        let Some(&hits) = hits_by_line.get(&line) else {
            continue;
        };
        if hits > 0 || reconciled.contains(&line) {
            covered += 1;
        } else if is_excused(line) {
            excused.push(line);
        } else {
            missed.push(line);
        }
    }
    Some(FileCoverage::new(file, covered, allowance, missed, excused).with_auditable(auditable))
}
