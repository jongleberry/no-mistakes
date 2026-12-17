use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod compile;
mod lists;
mod scan;

use compile::compile_options;

pub const RULE_ID: &str = "tsconfig-file-coverage";
pub(super) const DEFAULT_AUXILIARY_BASENAME: &str = "tsconfig.dependency-cruiser.json";

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ReasonedPath {
    pub(crate) path: String,
    pub(crate) reason: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AuxiliaryConfig {
    pub(crate) path: String,
    pub(crate) reason: String,
    pub(crate) required_basename: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) allow: Vec<ReasonedPath>,
    pub(crate) auxiliary_configs: Vec<AuxiliaryConfig>,
    pub(crate) required_basename: Option<String>,
}

pub(crate) struct CompiledAuxiliary {
    pub(super) path: String,
    pub(super) reason: String,
    pub(super) required_basename: String,
}

pub(crate) struct CompiledOptions {
    pub(super) allow: Vec<ReasonedPath>,
    pub(super) allow_indices: Vec<usize>,
    pub(super) auxiliary: Vec<CompiledAuxiliary>,
    pub(super) auxiliary_indices: Vec<usize>,
    pub(super) invalid: Vec<(String, String)>,
}

/// Run coverage against `all_files`. The filesystem dispatcher passes the
/// tracked inventory so untracked scratch files are omitted. Direct callers
/// should pass `snapshot.tracked_paths_from(files)` when a discovery snapshot
/// is available; otherwise this uses the supplied list unchanged.
pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let compiled = compile_options(&opts);
        let audit = super::allow_audit::AllowAudit::new_files(
            root,
            config,
            rule,
            Some(sources),
            "allow",
            opts.allow.len(),
        );
        let auxiliary_audit = super::allow_audit::AllowAudit::new_files(
            root,
            config,
            rule,
            Some(sources),
            "auxiliaryConfigs",
            opts.auxiliary_configs.len(),
        );
        let candidates =
            super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
        let selected_paths = candidates
            .iter()
            .map(|path| crate::codebase::ts_source::relative_slash_path(root, path))
            .collect::<std::collections::BTreeSet<_>>();
        findings.extend(scan::scan(
            root,
            &compiled,
            all_files,
            &candidates,
            sources,
            &audit.usage,
            &auxiliary_audit.usage,
        ));
        findings.extend(audit.finish_files(
            |index| {
                compiled
                    .allow_indices
                    .iter()
                    .position(|source| *source == index)
                    .is_some_and(|compiled_index| {
                        !compiled.allow[compiled_index].reason.trim().is_empty()
                            && selected_paths.contains(&compiled.allow[compiled_index].path)
                    })
            },
            |index| {
                compiled
                    .allow_indices
                    .iter()
                    .position(|source| *source == index)
                    .map_or_else(String::new, |compiled_index| {
                        compiled.allow[compiled_index].path.clone()
                    })
            },
            |index| opts.allow[index].path.clone(),
        ));
        findings.extend(auxiliary_audit.finish_files(
            |index| {
                compiled
                    .auxiliary_indices
                    .iter()
                    .position(|source| *source == index)
                    .is_some_and(|compiled_index| {
                        !compiled.auxiliary[compiled_index].reason.trim().is_empty()
                            && selected_paths.contains(&compiled.auxiliary[compiled_index].path)
                    })
            },
            |index| {
                compiled
                    .auxiliary_indices
                    .iter()
                    .position(|source| *source == index)
                    .map_or_else(String::new, |compiled_index| {
                        compiled.auxiliary[compiled_index].path.clone()
                    })
            },
            |index| opts.auxiliary_configs[index].path.clone(),
        ));
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

pub(super) fn finding(file: &str, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: 1,
        message,
        import: None,
        target: Some(file.to_string()),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
