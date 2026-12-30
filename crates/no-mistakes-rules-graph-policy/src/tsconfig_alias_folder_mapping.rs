use anyhow::Result;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::file_diagnostics::{route_application, sorted, AnalysisDiagnostics};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "tsconfig-alias-folder-mapping";

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AliasMapping {
    pub(crate) prefix: String,
    pub(crate) root: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) tsconfig: PathBuf,
    pub(crate) base_dir: String,
    pub(crate) mappings: Vec<AliasMapping>,
    /// When true, verify literal targets and wildcard parent directories exist.
    pub(crate) check_exists: bool,
}

mod anchor;
mod base_dir;
mod mapping;
mod targets;
mod unloaded;
use anchor::Anchor;
use base_dir::{option_fixes, OptionFix, BASE_URL};
use mapping::check_alias;
use targets::{bare_target_matches, build_path, target_exists, target_matches};

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<Options>().map(|_| ())
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        output.append(check_application(root, config, rule, None)?);
    }
    Ok(sorted(output).findings)
}

/// Both channels of the rule: a base that was not read follows `options.unanalyzable`.
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    no_mistakes_core::codebase::rules::file_diagnostics::collect_prepared_applications(
        RULE_ID,
        root,
        config.rule_applications(RULE_ID),
        sources,
        None,
        defer_suppression,
        |rule| check_application(root, config, rule, Some(sources)),
    )
}

fn check_application(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    sources: Option<&SourceStore>,
) -> Result<AnalysisDiagnostics> {
    let opts: Options = rule.try_rule_options()?;
    if opts.tsconfig.as_os_str().is_empty() || opts.mappings.is_empty() {
        return Ok(AnalysisDiagnostics::default());
    }
    let findings = check_tsconfig(root, &opts, sources)?;
    if findings.is_empty() {
        return Ok(AnalysisDiagnostics::default());
    }
    let filter =
        no_mistakes_core::codebase::rules::path_filter::RulePathFilter::new(root, config, rule)?;
    if !filter.is_match(&no_mistakes_core::config::resolve(root, &opts.tsconfig)) {
        return Ok(AnalysisDiagnostics::default());
    }
    let policy = config.effective_rule_analysis(rule)?.unanalyzable;
    // Only `unloaded` marks its findings as unanalyzable, so the others stay findings.
    Ok(route_application(policy, None, findings, |_| true))
}

fn check_tsconfig(
    root: &Path,
    opts: &Options,
    sources: Option<&SourceStore>,
) -> Result<Vec<RuleFinding>> {
    let tsconfig_path = no_mistakes_core::config::resolve(root, &opts.tsconfig);
    // A missing path is an intentional skip. A file that exists but cannot be
    // loaded must not pass silently: its alias mappings were not checked.
    if !tsconfig_path.is_file() {
        return Ok(Vec::new());
    }
    let loaded = match sources {
        Some(sources) => {
            no_mistakes_core::codebase::ts_resolver::load_tsconfig_with_path_locations_from_source_store(
                &tsconfig_path,
                sources,
            )
        }
        None => no_mistakes_core::codebase::ts_resolver::load_tsconfig_with_path_locations(&tsconfig_path),
    };
    let (ts_config, locations, unloaded) = match loaded {
        Ok(config) => config,
        Err(err) => {
            let file = relative_slash_path(root, &tsconfig_path);
            let message = format!(
                "{file}: tsconfig could not be loaded and alias mappings were not checked: {err}"
            );
            return Ok(vec![make_finding(&file, 1, &message)]);
        }
    };
    if !unloaded.is_empty() {
        return Ok(unloaded::findings(
            &relative_slash_path(root, &tsconfig_path),
            &unloaded,
        ));
    }
    if ts_config.paths.is_empty() {
        return Ok(Vec::new());
    }
    // Extends paths are normalized by the loader; callers may supply roots
    // containing `..`. Compare both lexical forms before rendering a relative path.
    let source_path = locations
        .as_ref()
        .map_or(tsconfig_path.as_path(), |locations| &locations.file);
    let tsconfig_str = relative_slash_path(
        &no_mistakes_core::codebase::ts_resolver::normalize_path(root),
        &no_mistakes_core::codebase::ts_resolver::normalize_path(source_path),
    );
    let anchor = Anchor::new(root, &ts_config);
    let all_paths: BTreeMap<String, Vec<String>> = ts_config.paths.into_iter().collect();
    let option_fixes = option_fixes(&anchor, &all_paths, opts);
    let mut findings = Vec::new();
    for (alias, targets) in &all_paths {
        findings.extend(check_alias(
            &anchor,
            &tsconfig_str,
            locations
                .as_ref()
                .and_then(|locations| locations.lines.get(alias))
                .copied()
                .unwrap_or(1),
            alias,
            targets,
            opts,
            &option_fixes,
        ));
    }
    Ok(findings)
}

fn make_finding(file: &str, line: usize, message: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: message.to_string(),
        import: None,
        target: None,
    }
}

#[cfg(test)]
mod tests;
