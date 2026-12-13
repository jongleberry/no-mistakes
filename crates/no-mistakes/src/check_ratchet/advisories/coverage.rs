use super::{line_at, site, BaselineSite, RuleFinding, SiteInput, SourceStore};
use crate::codebase::rules::COVERAGE_PATCH;
use std::{collections::BTreeMap, path::Path};

pub(super) fn applies(finding: &RuleFinding) -> bool {
    finding.rule == COVERAGE_PATCH && !finding.uncovered_lines.is_empty()
}

// A pooled percentage changes when covered files join the patch. Only the
// missed source lines identify debt, including misses outside the first file.
pub(super) fn sites(
    root: &Path,
    sources: &SourceStore,
    advisories: &[RuleFinding],
) -> Vec<BaselineSite> {
    let mut files = BTreeMap::new();
    let mut sites = Vec::new();
    for finding in advisories.iter().filter(|finding| applies(finding)) {
        for &line in &finding.uncovered_lines {
            let (source, _) = line_at(
                &mut files,
                sources,
                root,
                (&finding.file, line, COVERAGE_PATCH),
            );
            sites.push(site(SiteInput {
                rule: COVERAGE_PATCH,
                file: finding.file.clone(),
                line: Some(line),
                source,
                message: "uncovered changed line",
                target: finding.target.as_deref(),
                import: finding.import.as_deref(),
                exemption: None,
                sql: None,
            }));
        }
    }
    sites
}
