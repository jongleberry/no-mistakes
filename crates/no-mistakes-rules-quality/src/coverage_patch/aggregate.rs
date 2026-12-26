use super::{describe_lines, RULE_ID, TARGET};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;

#[derive(Clone)]
pub struct FileCoverage<'a> {
    file: &'a str,
    covered: usize,
    allowance: usize,
    missed: Vec<u32>,
    excused: Vec<u32>,
    auditable: bool,
}

impl<'a> FileCoverage<'a> {
    pub fn new(
        file: &'a str,
        covered: usize,
        allowance: usize,
        missed: Vec<u32>,
        excused: Vec<u32>,
    ) -> Self {
        Self {
            file,
            covered,
            allowance,
            missed,
            excused,
            auditable: true,
        }
    }

    /// Marks whether this file's allowance comes from an audited inline
    /// exception (`true`) or a baseline file (`false`). Probing never zeroes
    /// a non-audited allowance, so an audited exception cannot hide behind a
    /// fixed one and wrongly look necessary.
    pub fn with_auditable(mut self, auditable: bool) -> Self {
        self.auditable = auditable;
        self
    }
}

impl FileCoverage<'_> {
    pub fn file(&self) -> &str {
        self.file
    }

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
) -> (Vec<RuleFinding>, Vec<bool>) {
    let findings = pool_findings(files, entry, min, message);
    let mut used = vec![false; files.len()];
    // Probe removals greedily in order against one working pool: once a
    // removal is accepted the allowance stays zeroed, so two overlapping
    // exceptions cannot each look removable only because the other still
    // covers the shortfall.
    let mut working = files.to_vec();
    for index in 0..working.len() {
        if !working[index].auditable
            || working[index].allowance == 0
            || (working[index].missed.is_empty() && working[index].excused.is_empty())
        {
            continue;
        }
        let allowance = working[index].allowance;
        working[index].allowance = 0;
        if pool_findings(&working, entry, min, message) != findings {
            working[index].allowance = allowance;
            used[index] = true;
        }
    }
    (findings, used)
}

fn pool_findings(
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
                    with_message(
                        message,
                        "uncovered line excused by a disable directive".to_owned(),
                    ),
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
        let text = with_message(
            message,
            format!(
                "{} entry {}: {summary}. {} {}/{} (test {})",
                RULE_ID,
                entry.unwrap_or("1"),
                file.file,
                file.covered,
                file.covered + file.missed.len(),
                describe_lines(&file.missed)
            ),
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
        return with_message(
            message,
            format!("test {}: {summary}", describe_lines(&anchor.missed)),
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
    with_message(
        message,
        format!("{RULE_ID} entry {entry}: {summary}. {details}"),
    )
}
