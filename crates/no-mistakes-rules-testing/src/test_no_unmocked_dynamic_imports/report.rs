use super::checker::DynamicImportKey;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashSet;

pub struct ReachableFinding {
    pub key: DynamicImportKey,
    pub finding: RuleFinding,
}

pub struct ReachableResult {
    pub findings: Vec<ReachableFinding>,
    pub covered: HashSet<DynamicImportKey>,
}

pub fn collect_outcome(
    result: &mut ReachableResult,
    outcome: super::checker::DynamicImportOutcome,
) {
    if outcome.covered {
        result.covered.insert(outcome.key);
        return;
    }
    result.findings.extend(
        outcome
            .findings
            .into_iter()
            .map(|finding| ReachableFinding {
                key: outcome.key.clone(),
                finding,
            }),
    );
}

#[derive(Default)]
pub struct PerTestResult {
    pub direct_findings: Vec<RuleFinding>,
    pub reachable_findings: Vec<ReachableFinding>,
    pub covered_reachable_imports: HashSet<DynamicImportKey>,
    pub reachable_suppression_file: Option<String>,
}

pub fn assemble(
    shape_findings: Vec<RuleFinding>,
    per_test: Vec<Vec<PerTestResult>>,
) -> (Vec<RuleFinding>, Vec<Option<String>>) {
    let mut findings = Vec::new();
    let mut suppression_sources = Vec::new();
    // Shape diagnostics are ordinary findings. Each one needs a suppression
    // slot so the later zip does not drop them or the imports that follow.
    for finding in shape_findings {
        findings.push(finding);
        suppression_sources.push(None);
    }
    for result in per_test.into_iter().flatten() {
        let reachable_suppression_file = result.reachable_suppression_file;
        for finding in result.direct_findings {
            findings.push(finding);
            suppression_sources.push(None);
        }
        for entry in result.reachable_findings {
            if result.covered_reachable_imports.contains(&entry.key) {
                continue;
            }
            findings.push(entry.finding);
            suppression_sources.push(reachable_suppression_file.clone());
        }
    }
    // Keep the internal provenance aligned with findings after deterministic
    // ordering. Public findings retain their helper location; only the
    // suppression source lookup may use the originating disabled test.
    let mut paired = findings
        .into_iter()
        .zip(suppression_sources)
        .collect::<Vec<_>>();
    paired.sort_by(|(a, source_a), (b, source_b)| {
        (&a.file, a.line, &a.target)
            .cmp(&(&b.file, b.line, &b.target))
            .then_with(|| a.cmp(b))
            .then_with(|| source_a.cmp(source_b))
    });
    paired.dedup();
    paired.into_iter().unzip()
}
