mod csharp;
mod declarations;
mod python;
mod rust;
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
                    record_failure(
                        &mut reported_failures,
                        &mut failures,
                        &finding.file,
                        message,
                    );
                    continue;
                }
            };
        let target = finding.target.as_deref();
        let import = finding.import.as_deref();
        for &line in &finding.uncovered_lines {
            if decls.in_opaque_span(line) {
                record_failure(
                    &mut reported_failures,
                    &mut failures,
                    &finding.file,
                    "cannot determine declaration scopes inside opaque Rust macro input",
                );
                continue;
            }
            let declaration = declarations::select_enclosing(&decls.spans, line);
            if declaration.is_some_and(|name| decls.is_ambiguous_name(name)) {
                let seen = &mut reported_failures;
                let out = &mut failures;
                let file = &finding.file;
                let message = "cannot distinguish same-named Rust declaration scopes";
                record_failure(seen, out, file, message);
                continue;
            }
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
                legacy_message: None,
                target,
                import,
                exemption: None,
                sql: None,
            });
            let text = source.split_whitespace().collect::<Vec<_>>().join(" ");
            let next = match declaration {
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

fn record_failure(
    reported_failures: &mut BTreeSet<String>,
    failures: &mut Vec<CheckFailure>,
    file: &str,
    message: &str,
) {
    if reported_failures.insert(file.to_owned()) {
        failures.push(CheckFailure {
            consumer: COVERAGE_PATCH.to_owned(),
            file: Some(PathBuf::from(file)),
            property: Some("declaration-scopes".to_owned()),
            message: message.to_owned(),
        });
    }
}

#[cfg(test)]
mod csharp_tests;
#[cfg(test)]
mod rust_tests;
#[cfg(test)]
mod tests;

// Tree-sitter exposes whitespace as gaps and comments as extras. Use leaves
// so formatting inside a nested type cannot affect the declaration key.
fn type_tokens(node: tree_sitter::Node<'_>, source: &str) -> String {
    if node.child_count() == 0 {
        return source[node.byte_range()].to_owned();
    }
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|child| !child.is_extra())
        .map(|child| type_tokens(child, source))
        .collect::<Vec<_>>()
        .join(" ")
}
