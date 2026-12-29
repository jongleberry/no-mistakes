//! Provider annotations apply only to the reports selected by lcovFiles.
use crate::baseline::relative_glob_path;
use anyhow::{ensure, Result};
use globset::GlobBuilder;
use serde::Deserialize;
use std::collections::BTreeMap;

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
        ensure!(found_report, "{rule}: options.lcovProviders pattern `{pattern}` matched no report; correct the pattern or add the report to options.lcovFiles");
    }
    Ok(result)
}

/// Validate a skipped patch without requiring coverage artifacts. A configured
/// glob can select a more specific provider path even before the report exists.
pub fn validate_configured(rule: &str, providers: &LcovProviders, files: &[String]) -> Result<()> {
    let mut names = Vec::new();
    for file in files {
        let glob = relative_glob_path(rule, "options.lcovFiles", file)?;
        let matcher = GlobBuilder::new(&glob)
            .literal_separator(true)
            .build()?
            .compile_matcher();
        names.push(file.as_str());
        names.extend(
            providers
                .keys()
                .filter(|name| matcher.is_match(name))
                .map(String::as_str),
        );
    }
    resolve(rule, providers, names.into_iter())?;
    Ok(())
}
