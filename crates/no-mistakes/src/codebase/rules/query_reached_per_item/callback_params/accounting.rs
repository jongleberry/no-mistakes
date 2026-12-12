use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::{
    suppress_domain_findings_with_source_locations, SuppressedFinding, SuppressionTarget,
};
use std::path::Path;

// Both physical call offsets participate in deduplication before projecting
// into the public ledger, which only has line-level locations.
pub(in super::super) type Downstream = ((u32, RuleFinding), (String, usize, u32));

pub(in super::super) fn account_downstream(
    root: &Path,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    mut downstream: Vec<Downstream>,
    suppressed: &mut Vec<SuppressedFinding>,
    findings: &mut Vec<(u32, RuleFinding)>,
) {
    if let Some(sources) = sources {
        downstream.sort();
        downstream.dedup();
        suppressed.extend(suppress_domain_findings_with_source_locations(
            root,
            &mut downstream,
            sources,
            |((_, finding), _)| SuppressionTarget {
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
            |(_, (file, line, _))| Some((file.as_str(), Some(*line))),
        ));
        findings.extend(downstream.into_iter().map(|(item, _)| item));
    }
}
