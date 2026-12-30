use anyhow::Result;
use no_mistakes_core::codebase::rules;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod lists;
mod scan;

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

pub(crate) struct CompiledAllow {
    pub(super) index: usize,
    pub(super) path: String,
    pub(super) reason: String,
}

pub(crate) struct CompiledAuxiliary {
    pub(super) index: usize,
    pub(super) path: String,
    pub(super) reason: String,
    pub(super) required_basename: String,
}

pub(crate) struct CompiledOptions {
    pub(super) allow: Vec<CompiledAllow>,
    pub(super) auxiliary: Vec<CompiledAuxiliary>,
    pub(super) invalid: Vec<(&'static str, usize, String)>,
    pub(super) config: ConfigEntries,
}

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<Options>().map(|_| ())
}

#[cfg(test)]
pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = rules::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let mut compiled = compile_options(&opts);
        compiled.config = rules::config_diagnostic::config_entries(root, config, sources, rule);
        findings.extend(rules::allow_audit::missing_file_findings(
            root,
            config,
            rule,
            sources,
            "allow",
            opts.allow.iter().map(|entry| {
                (
                    normalize_rel(&entry.path).unwrap_or_default(),
                    entry.path.clone(),
                )
            }),
        ));
        let candidates =
            rules::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
        findings.extend(scan::scan(root, &compiled, all_files, &candidates, sources));
    }
    rules::sort_findings(&mut findings);
    Ok(findings)
}

fn compile_options(opts: &Options) -> CompiledOptions {
    let default_basename = opts
        .required_basename
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(DEFAULT_AUXILIARY_BASENAME);
    let mut invalid = Vec::new();
    let allow = opts
        .allow
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            Some(CompiledAllow {
                index,
                path: compiled_path(("allow", index), &entry.path, &mut invalid)?,
                reason: entry.reason.clone(),
            })
        })
        .collect();
    let auxiliary = opts
        .auxiliary_configs
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let path = compiled_path(("auxiliaryConfigs", index), &entry.path, &mut invalid)?;
            Some(CompiledAuxiliary {
                index,
                path,
                reason: entry.reason.clone(),
                required_basename: entry
                    .required_basename
                    .as_deref()
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .unwrap_or(default_basename)
                    .to_string(),
            })
        })
        .collect();
    CompiledOptions {
        allow,
        auxiliary,
        invalid,
        config: ConfigEntries::default(),
    }
}

fn compiled_path(
    (option, index): (&'static str, usize),
    path: &str,
    invalid: &mut Vec<(&'static str, usize, String)>,
) -> Option<String> {
    let normalized = normalize_rel(path);
    if normalized.is_none() {
        invalid.push((option, index, path.to_string()));
    }
    normalized
}

pub(super) fn normalize_rel(path: &str) -> Option<String> {
    let normalized = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(path));
    if no_mistakes_rule_kernel::paths::is_portably_absolute_path(Path::new(path)) {
        return None;
    }
    let mut parts = Vec::new();
    for part in normalized.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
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

#[cfg(test)]
mod tests;
