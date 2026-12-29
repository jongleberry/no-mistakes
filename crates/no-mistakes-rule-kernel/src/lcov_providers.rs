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
