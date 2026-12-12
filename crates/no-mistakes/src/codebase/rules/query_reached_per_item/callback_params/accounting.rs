use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::{
    suppress_domain_findings_with_source_locations, SuppressedFinding, SuppressionTarget,
};
use std::path::Path;

pub(in super::super) fn account_downstream(
    root: &Path,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    pending: Vec<super::super::traces::Pending>,
    suppressed: &mut Vec<SuppressedFinding>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    let mut downstream = Vec::new();
    for item in pending {
        if let Some(source) = item.downstream {
            downstream.push((item.finding, source));
        } else {
            findings.push(item.finding);
        }
    }
    if let Some(sources) = sources {
        suppressed.extend(suppress_domain_findings_with_source_locations(
            root,
            &mut downstream,
            sources,
            |(finding, _)| SuppressionTarget {
                domain: if finding.causes.is_empty() {
                    "rules"
                } else {
                    "advisories"
                },
                rule: &finding.rule,
                file: &finding.file,
                line: Some(finding.line),
                reason: &finding.message,
                identity: None,
            },
            |(_, (file, line))| Some((file.as_str(), Some(*line))),
        ));
    }
    findings.extend(downstream.into_iter().map(|(item, _)| item));
    findings.sort();
    findings
}
