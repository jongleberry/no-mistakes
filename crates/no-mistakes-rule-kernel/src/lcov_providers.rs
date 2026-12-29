//! Provider annotations apply only to the reports selected by lcovFiles.
use crate::baseline::relative_glob_path;
use crate::paths::relative_slash_path;
use anyhow::{ensure, Result};
use globset::GlobBuilder;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum LcovProvider {
    Bun,
    VitestV8,
}

pub type LcovProviders = BTreeMap<String, LcovProvider>;

pub fn resolve<'a>(
    rule: &str,
    providers: &LcovProviders,
    reports: impl Iterator<Item = &'a str> + Clone,
) -> Result<BTreeMap<&'a str, LcovProvider>> {
    match_reports(rule, providers, reports, true)
}

fn match_reports<'a>(
    rule: &str,
    providers: &LcovProviders,
    reports: impl Iterator<Item = &'a str> + Clone,
    names_complete: bool,
) -> Result<BTreeMap<&'a str, LcovProvider>> {
    let mut result = BTreeMap::new();
    for (pattern, &provider) in providers {
        let glob = relative_glob_path(rule, "options.lcovProviders", pattern)?;
        let matcher = GlobBuilder::new(&glob)
            .literal_separator(true)
            .build()?
            .compile_matcher();
        let mut found_report = false;
        for name in reports.clone().filter(|name| matcher.is_match(name)) {
            found_report = true;
            ensure!(result.insert(name, provider).is_none_or(|old| old == provider),
                "{rule}: conflicting options.lcovProviders for {name}; narrow the patterns to one provider per report");
        }
        ensure!(!names_complete || found_report, "{rule}: options.lcovProviders pattern `{pattern}` matched no report; correct the pattern or add the report to options.lcovFiles");
    }
    Ok(result)
}

pub fn has_glob_meta(value: &str) -> bool {
    value.contains(['*', '?', '[', ']', '{', '}'])
}

/// A skipped patch has no report inventory. Check known literals for conflicts,
/// but only reject unmatched providers when every report name is known.
pub fn validate_configured(
    root: &Path,
    rule: &str,
    providers: &LcovProviders,
    files: &[String],
) -> Result<()> {
    let literals = files
        .iter()
        .filter(|file| !has_glob_meta(file))
        .map(|file| relative_slash_path(root, Path::new(file)))
        .collect::<Vec<_>>();
    let names_complete = literals.len() == files.len();
    match_reports(
        rule,
        providers,
        literals.iter().map(String::as_str),
        names_complete,
    )?;
    Ok(())
}
