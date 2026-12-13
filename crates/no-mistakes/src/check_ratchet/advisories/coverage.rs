mod csharp;
mod declarations;
mod python;
mod swift;

use super::{
    fingerprint, line_at, site, BaselineSite, CheckFactMap, RuleFinding, SiteInput, SourceStore,
};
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
    facts: &CheckFactMap,
    advisories: &[RuleFinding],
) -> Vec<BaselineSite> {
    let mut files = BTreeMap::new();
    let mut decl_cache = BTreeMap::new();
    let mut sites = Vec::new();
    for finding in advisories.iter().filter(|finding| applies(finding)) {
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
            if let Some(decl) = declarations::enclosing_declaration(
                &mut decl_cache,
                root,
                sources,
                facts,
                &finding.file,
                line,
            ) {
                let text = source.split_whitespace().collect::<Vec<_>>().join(" ");
                let legacy = std::mem::replace(
                    &mut item.fingerprint,
                    fingerprint([
                        "line",
                        text.as_str(),
                        target.unwrap_or(""),
                        import.unwrap_or(""),
                        "decl",
                        decl,
                    ]),
                );
                item.legacy_fingerprints.insert(0, legacy);
            }
            sites.push(item);
        }
    }
    sites
}

#[cfg(test)]
mod tests;
