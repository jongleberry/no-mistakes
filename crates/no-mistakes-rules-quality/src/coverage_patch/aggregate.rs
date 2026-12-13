use super::{describe_lines, PatchCoverage, RULE_ID, TARGET};
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

pub struct FileCoverage<'a> {
    file: &'a str,
    covered: usize,
    allowance: usize,
    missed: Vec<u32>,
    excused: Vec<u32>,
}

impl PatchCoverage {
    pub fn measure<'a>(
        &self,
        file: &'a str,
        added: &BTreeSet<u32>,
        reconciled: &BTreeSet<u32>,
        baseline: &BaselineIndex,
        excused: impl Fn(u32) -> bool,
    ) -> Option<FileCoverage<'a>> {
        let record = self.report.files.get(file)?;
        let mut result = FileCoverage {
            file,
            covered: 0,
            allowance: baseline
                .get(file, TARGET)
                .map_or(0, |e| e.entry.max as usize),
            missed: Vec::new(),
            excused: Vec::new(),
        };
        for &line in added {
            let Some(&hits) = record.lines.get(&line) else {
                continue;
            };
            if hits > 0 || reconciled.contains(&line) {
                result.covered += 1;
            } else if excused(line) {
                result.excused.push(line);
            } else {
                result.missed.push(line);
            }
        }
        Some(result)
    }
}

impl FileCoverage<'_> {
    fn misses(&self, raw: bool) -> usize {
        let count = self.missed.len() + if raw { self.excused.len() } else { 0 };
        if count <= self.allowance {
            0
        } else {
            count
        }
    }

    fn finding(&self, lines: &[u32], message: String) -> RuleFinding {
        RuleFinding {
            rule: RULE_ID.to_owned(),
            file: self.file.to_owned(),
            line: lines[0] as usize,
            message,
            import: None,
            target: Some(TARGET.to_owned()),
            causes: Vec::new(),
            uncovered_lines: lines.iter().map(|&line| line as usize).collect(),
        }
    }
}

pub(super) fn evaluate_pool(
    files: &[FileCoverage<'_>],
    entry: Option<&str>,
    min: u32,
    message: Option<&str>,
) -> Vec<RuleFinding> {
    let covered = files.iter().map(|f| f.covered).sum::<usize>();
    let total = |raw| covered + files.iter().map(|f| f.misses(raw)).sum::<usize>();
    let passes = |count: usize| covered as u128 * 100 >= count as u128 * u128::from(min);
    let mut findings = Vec::new();
    // Only consume directives if the unexcused pool would have failed.
    if passes(total(true)) {
        return findings;
    }
    for file in files {
        if file.misses(true) > 0 {
            for &line in &file.excused {
                findings.push(file.finding(
                    &[line],
                    "uncovered line excused by a disable directive".to_owned(),
                ));
            }
        }
    }
    let total = total(false);
    if passes(total) {
        return findings;
    }
    let mut failures = files.iter().filter(|f| f.misses(false) > 0);
    let Some(anchor) = failures.next() else {
        return findings;
    };
    let summary = format!(
        "{covered}/{total} instrumented changed lines are covered; at least {min}% required"
    );
    let text = failure_message(files, entry, message, anchor, &summary);
    findings.push(anchor.finding(&anchor.missed, text));
    // Preserve file-local evidence for annotations and advisory baselines. Only
    // the first finding needs the full breakdown, which can be large.
    for file in failures {
        let text = format!(
            "{} entry {}: {summary}. {} {}/{} (test {})",
            RULE_ID,
            entry.unwrap_or("1"),
            file.file,
            file.covered,
            file.covered + file.missed.len(),
            describe_lines(&file.missed)
        );
        findings.push(file.finding(&file.missed, text));
    }
    findings
}

fn failure_message(
    files: &[FileCoverage<'_>],
    entry: Option<&str>,
    message: Option<&str>,
    anchor: &FileCoverage<'_>,
    summary: &str,
) -> String {
    let contributors = files.iter().filter(|f| f.covered + f.misses(false) > 0);
    if entry.is_none() && contributors.clone().nth(1).is_none() {
        return message.map_or_else(
            || format!("test {}: {summary}", describe_lines(&anchor.missed)),
            str::to_owned,
        );
    }
    let entry = entry.unwrap_or("1");
    let details = contributors
        .map(|file| {
            let missed = file.misses(false);
            let count = file.covered + missed;
            let mut detail = format!("{} {}/{count}", file.file, file.covered);
            if missed > 0 {
                detail.push_str(&format!(" (test {})", describe_lines(&file.missed)));
            }
            detail
        })
        .collect::<Vec<_>>()
        .join(", ");
    let prefix = message.map_or(String::new(), |text| format!("{text} "));
    format!("{prefix}{RULE_ID} entry {entry}: {summary}. {details}")
}
