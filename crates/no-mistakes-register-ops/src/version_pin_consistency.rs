use anyhow::Result;
use no_mistakes_core::codebase::rules as core_rules;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod key;
mod parse;
mod path;
mod scan;
mod source;

pub const RULE_ID: &str = "version-pin-consistency";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) source_file: String,
    pub(crate) source_key: String,
    pub(crate) anchors: Option<Vec<Anchor>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Anchor {
    pub(crate) file: String,
    pub(crate) pattern: String,
    pub(crate) label: String,
}

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    validate_options(&rule.strict_rule_options()?)
}

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        validate_options(&opts)?;
        let target_roots = core_rules::target_roots(root, config, rule);
        let skip = core_rules::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| {
                core_rules::file_allowed_by_roots_and_skip(root, &skip, path, &target_roots)
            })
            .cloned()
            .collect();
        let files = core_rules::path_filter::filter_rule_files(root, config, rule, &files)?;
        if files.is_empty() {
            continue;
        }
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        for finding in scan::scan(root, &opts, &files, sources, defer_suppression) {
            if finding.target.as_deref() == Some("unanalyzable") {
                diagnostics.unanalyzable(policy, finding);
            } else {
                diagnostics.findings.push(finding);
            }
        }
    }
    core_rules::sort_findings(&mut diagnostics.findings);
    core_rules::sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

#[cfg(test)]
mod tests;

pub(crate) fn validate_options(opts: &Options) -> Result<()> {
    anyhow::ensure!(
        !opts.source_file.trim().is_empty(),
        "{RULE_ID}: options.sourceFile is required and must not be empty"
    );
    anyhow::ensure!(
        !opts.source_key.trim().is_empty(),
        "{RULE_ID}: options.sourceKey is required and must not be empty"
    );
    anyhow::ensure!(
        opts.anchors.is_some(),
        "{RULE_ID}: options.anchors is required"
    );
    Ok(())
}
