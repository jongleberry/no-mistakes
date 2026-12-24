use super::manifests::collect;
use super::{Options, RULE_ID};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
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
        scan(root, &rule.try_rule_options()?, all_files, sources)
    })
}

fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    if opts.roots.is_empty() || opts.dependency_name_prefixes.is_empty() {
        return Ok(Vec::new());
    }
    let (manifests, unparsed) = collect(root, files, sources);
    let mut findings = unparsed_findings(root, opts, &manifests, &unparsed)?;
    findings.extend(evaluate(root, opts, &manifests, sources)?);
    Ok(findings)
}
