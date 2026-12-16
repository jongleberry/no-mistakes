use super::file_diagnostics::{self, InputUncertainty};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::package_json_export_target_prefix::{check as evaluate, finding};
use rayon::prelude::*;
use serde::Deserialize;

use std::path::{Path, PathBuf};

pub use no_mistakes_rules_quality::package_json_export_target_prefix::RULE_ID;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::codebase::rules) struct Options {}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    super::check_sourced_standalone(root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        rule.try_rule_options::<Options>()?;
        let manifests = super::selected_rule_files_matching_with_sources(
            root,
            config,
            rule,
            files,
            sources,
            |path| path.file_name().is_some_and(|name| name == "package.json"),
        )?;
        let findings = manifests
            .par_iter()
            .flat_map(|path| check_manifest(root, path, sources))
            .collect();
        output.append(file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(file_diagnostics::sorted(output))
}

fn check_manifest(root: &Path, path: &Path, sources: &SourceStore) -> Vec<RuleFinding> {
    let file = relative_slash_path(root, path);
    let manifest = match sources.parse_json_path(path) {
        Ok(manifest) => manifest,
        Err(error) => {
            return vec![finding(&file, 1, "unanalyzable".into(), format!(
                "{file}: cannot verify package export targets ({error}). Repair the JSON or restore read access."
            ))];
        }
    };
    let locations = std::cell::OnceCell::new();
    evaluate(file, &manifest, |key| {
        locations
            .get_or_init(|| sources.config_locations(path))
            .as_ref()?
            .line(key)
    })
}
