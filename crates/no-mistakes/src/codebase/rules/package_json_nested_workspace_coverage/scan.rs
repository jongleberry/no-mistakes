use super::manifests::collect;
use super::{Options, RULE_ID};
use crate::codebase::rules::selected_files::selected_rule_files_with_sources;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::package_json_nested_workspace_coverage::{
    evaluate, unparsed_findings,
};

use std::path::{Path, PathBuf};

pub(super) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    super::super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        scan(root, config, rule, all_files, sources)
    })
}

fn scan(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    let opts: Options = rule.try_rule_options()?;
    if opts.roots.is_empty() || opts.dependency_name_prefixes.is_empty() {
        return Ok(Vec::new());
    }
    let (manifests, unparsed) = collect(root, files, sources);
    // A template cannot hold a comment, so the rule entry has to be able to
    // leave it out. The exclusion narrows only what is reported: the roots are
    // worked out from every file, because a broken root manifest that is
    // excluded still makes everything below it a root's coverage to check.
    // Readable manifests stay: they are dependency targets.
    let paths: Vec<_> = unparsed.iter().map(|file| file.path.clone()).collect();
    let selected = selected_rule_files_with_sources(root, config, rule, &paths, sources)?
        .iter()
        .map(|path| crate::codebase::ts_source::relative_slash_path(root, path))
        .collect::<std::collections::BTreeSet<_>>();
    let mut findings = unparsed_findings(root, &opts, &manifests, &unparsed)?;
    findings.retain(|finding| selected.contains(&finding.file));
    findings.extend(evaluate(root, &opts, &manifests, sources)?);
    Ok(findings)
}
