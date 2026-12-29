//! Opt-in check for Vite `optimizeDeps.include` entries shaped `parent > child`.

use anyhow::Result;
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::codebase::rules::{sort_findings, suppress_rule_findings_with_sources};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod alias_targets;
mod closure;
mod closure_aliases;
mod config_object;
mod declared;
mod entry_imports;
mod imports_map;
mod include_config;
mod include_source;
mod manifest;
mod mappings;
mod scan;
mod specifier;

pub use no_mistakes_core::codebase::rules::vite_optimize_deps_nested_imports::RULE_ID;

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct IncludeSource {
    pub(super) module: String,
    pub(super) export: String,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Options {
    config_files: Option<Vec<String>>,
    packages: Option<Vec<String>>,
    include_sources: Option<Vec<IncludeSource>>,
    ignore_packages: Option<Vec<String>>,
}

pub fn validate_options(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<Options>().map(drop)
}

pub fn check_with_files_sources_and_deferred_suppression(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let anchor = ConfigAnchor::resolve(root, config, Some(sources), rule);
        let mut batch = match required(&opts) {
            Ok(scope) if scope.packages.is_empty() => Vec::new(),
            Ok(scope) => scan::evaluate(
                root,
                sources,
                &scope.configs,
                &scope.packages,
                all_files,
                &scope.include_sources,
                &scope.ignore_packages,
            )?,
            Err(missing) => vec![anchor.emit(
                RULE_ID,
                anchor.option_line(missing.key),
                format!("{RULE_ID}: {}", missing.message),
                None,
                None,
            )],
        };
        if let Some(prefix) = &rule.message {
            for finding in &mut batch {
                finding.message = with_message(Some(prefix), std::mem::take(&mut finding.message));
            }
        }
        findings.extend(batch);
    }
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut findings, sources);
    }
    sort_findings(&mut findings);
    Ok(findings)
}

struct RequiredScope {
    configs: Vec<String>,
    packages: Vec<String>,
    include_sources: Vec<IncludeSource>,
    ignore_packages: Vec<String>,
}

struct MissingOption {
    key: &'static str,
    message: String,
}

fn required(opts: &Options) -> std::result::Result<RequiredScope, MissingOption> {
    match (&opts.config_files, &opts.packages) {
        (Some(configs), Some(packages)) => Ok(RequiredScope {
            configs: configs.clone(),
            packages: packages.clone(),
            include_sources: opts.include_sources.clone().unwrap_or_default(),
            ignore_packages: opts.ignore_packages.clone().unwrap_or_default(),
        }),
        (None, None) => Err(MissingOption {
            key: "configFiles",
            message: "configFiles and packages are required and have no default; list the Vite config files and the package directories in scope".to_string(),
        }),
        (None, Some(_)) => Err(MissingOption {
            key: "configFiles",
            message: "configFiles is required and has no default; list the Vite config files to read".to_string(),
        }),
        (Some(_), None) => Err(MissingOption {
            key: "packages",
            message: "packages is required and has no default; list the package directories in scope".to_string(),
        }),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "coverage_tests.rs"]
mod coverage_tests;

#[cfg(test)]
#[path = "include_form_tests.rs"]
mod include_form_tests;

#[cfg(test)]
#[path = "closure_aliases_tests.rs"]
mod closure_aliases_tests;
#[cfg(test)]
#[path = "closure_follow_tests.rs"]
mod closure_follow_tests;
#[cfg(test)]
#[path = "closure_tests.rs"]
mod closure_tests;
