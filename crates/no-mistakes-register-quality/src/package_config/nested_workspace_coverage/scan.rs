use super::manifests::{collect, StoreInputs};
use super::{Options, RULE_ID};
use anyhow::Result;
use no_mistakes_core::codebase::rules::selected_files::{
    coverage_scope, selected_rule_files_matching_with_sources,
};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::package_json_nested_workspace_coverage::{
    evaluate, unparsed_findings,
};

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    no_mistakes_core::codebase::rules::selected_files::run_parallel_rule_applications(
        config,
        RULE_ID,
        &|rule| scan(root, config, rule, all_files, sources),
    )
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
    // The filters choose which roots are reported. A readable manifest that they
    // leave out still says what the others depend on. One that cannot be read is
    // reported below such a root even when `include` names only the root, and
    // only `exclude`, `projects` and `skipDirectories` leave it out.
    let selected: BTreeSet<_> =
        selected_rule_files_matching_with_sources(root, config, rule, files, sources, |path| {
            path.file_name().is_some_and(|name| name == "package.json")
        })?
        .iter()
        .map(|path| relative_slash_path(root, path))
        .collect();
    let mut findings = unparsed_findings(
        root,
        &opts,
        &manifests,
        &unparsed,
        |path| selected.contains(&relative_slash_path(root, path)),
        coverage_scope(root, config, rule, sources)?,
    )?;
    let mut compared = evaluate(root, &opts, &manifests, &StoreInputs(sources))?;
    compared.retain(|finding| selected.contains(&finding.file));
    findings.extend(compared);
    Ok(findings)
}
