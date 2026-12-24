use super::manifests::collect;
use super::{Options, RULE_ID};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;

use std::path::{Path, PathBuf};

pub(super) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    super::super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let filter = super::super::path_filter::RulePathFilter::new(root, config, rule)?;
        let mut findings = scan(root, &rule.try_rule_options()?, all_files, sources)?;
        // The filters choose what is reported. A manifest that they leave out still
        // says what the others depend on.
        findings.retain(|finding| {
            filter.is_match(&crate::config::resolve(root, Path::new(&finding.file)))
        });
        Ok(findings)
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
    let manifests = collect(root, files, sources);
    no_mistakes_rules_quality::package_json_nested_workspace_coverage::evaluate(
        root, opts, &manifests, sources,
    )
}
