use super::prepared::PreparedRule;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::swift_max_lines_per_file::evaluate;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    prepared: &PreparedRule,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Vec<RuleFinding> {
    let mut findings: Vec<RuleFinding> = files
        .par_iter()
        .filter_map(|path| {
            let limit = prepared.limit_for(root, path);
            let rel = relative_slash_path(root, path);
            let finding = match super::super::source_access::checked_source(
                sources,
                path,
                root,
                super::RULE_ID,
            ) {
                Ok(content) => {
                    prepared.allow.checked(path);
                    evaluate(root, path, &content, limit)
                }
                Err(finding) => Some(*finding),
            };
            if prepared.allow.suppress(&rel, finding.is_some()) {
                return None;
            }
            finding
        })
        .collect();
    super::super::sort_findings::sort_by_file(&mut findings);
    findings
}
