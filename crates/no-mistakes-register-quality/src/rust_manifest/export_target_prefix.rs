use anyhow::Result;
use no_mistakes_core::codebase::rules::file_diagnostics::{self, InputUncertainty};
use no_mistakes_core::codebase::rules::selected_rule_files_matching_with_sources;
use no_mistakes_core::codebase::rules::source_store_for_files;
use no_mistakes_core::codebase::ts_source::{discover_files, relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::package_json_export_target_prefix::{
    check as evaluate, finding, Options, RULE_ID,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(crate) fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    let sources = source_store_for_files(&files);
    diagnostics_with_files_and_sources(root, config, &files, &sources, false)
        .map(|output| output.findings)
}

pub(crate) fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        rule.try_rule_options::<Options>()?;
        let manifests = selected_rule_files_matching_with_sources(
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
    evaluate(&file, &manifest, |key| {
        locations
            .get_or_init(|| sources.config_locations(path))
            .as_ref()?
            .line(key)
    })
}
