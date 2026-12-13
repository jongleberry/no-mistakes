mod csharp;
mod declarations;
mod python;
mod swift;

use super::{
    fingerprint, line_at, site, BaselineSite, CheckFactMap, RuleFinding, SiteInput, SourceStore,
};
use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::rules::COVERAGE_PATCH;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn applies(finding: &RuleFinding) -> bool {
    finding.rule == COVERAGE_PATCH && !finding.uncovered_lines.is_empty()
}

// A pooled percentage changes when covered files join the patch. Only the
// missed source lines identify debt, including misses outside the first file.
pub(super) fn sites(
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    advisories: &[RuleFinding],
) -> (Vec<BaselineSite>, Vec<CheckFailure>) {
    let mut files = BTreeMap::new();
    let mut decl_cache = BTreeMap::new();
    let mut reported_failures = BTreeSet::new();
    let mut failures = Vec::new();
    let mut sites = Vec::new();
    for finding in advisories.iter().filter(|finding| applies(finding)) {
        let decls =
            match declarations::for_file(&mut decl_cache, root, sources, facts, &finding.file) {
                Ok(decls) => decls,
                Err(message) => {
                    if reported_failures.insert(finding.file.clone()) {
                        failures.push(CheckFailure {
                            consumer: COVERAGE_PATCH.to_owned(),
                            file: Some(PathBuf::from(&finding.file)),
                            property: Some("declaration-scopes".to_owned()),
                            message: message.to_owned(),
                        });
                    }
                    continue;
                }
            };
        let target = finding.target.as_deref();
        let import = finding.import.as_deref();
        for &line in &finding.uncovered_lines {
            let (source, _) = line_at(
                &mut files,
                sources,
                root,
                (&finding.file, line, COVERAGE_PATCH),
            );
            let mut item = site(SiteInput {
                rule: COVERAGE_PATCH,
                file: finding.file.clone(),
                line: Some(line),
                source,
                message: "uncovered changed line",
                target,
                import,
                exemption: None,
                sql: None,
            });
            let text = source.split_whitespace().collect::<Vec<_>>().join(" ");
            let next = match declarations::select_enclosing(decls, line) {
                Some(decl) => fingerprint([
                    "line",
                    text.as_str(),
                    target.unwrap_or(""),
                    import.unwrap_or(""),
                    "decl",
                    decl,
                ]),
                None => fingerprint([
                    "line",
                    text.as_str(),
                    target.unwrap_or(""),
                    import.unwrap_or(""),
                    "scope",
                    "file",
                ]),
            };
            // Keep the pre-upgrade unscoped line hash only as a migration alias so
            // fresh top-level allowances cannot transfer into functions after refresh.
            let legacy = std::mem::replace(&mut item.fingerprint, next);
            item.legacy_fingerprints.insert(0, legacy);
            sites.push(item);
        }
    }
    (sites, failures)
}

#[cfg(test)]
mod tests;
