mod helpers;
pub(crate) mod prepared;

use anyhow::Result;
use no_mistakes_core::codebase::check_facts::PreparedCompanionImportPlan;
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::required_companion_imports::{
    self, CompanionImportFacts, CompanionImportSourceCheck,
};
use no_mistakes_ts_facts::extract::ExtractedImport;
use serde::Deserialize;
use std::path::Path;
use std::sync::Arc;

pub const RULE_ID: &str = "required-companion-imports";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) source_dirs: Vec<String>,
    pub(crate) source_globs: Vec<String>,
    pub(crate) source_extensions: Vec<String>,
    pub(crate) direct_child_only: bool,
    pub(crate) exclude_basenames: Vec<String>,
    pub(crate) exclude_prefixes: Vec<String>,
    pub(crate) companion_globs: Vec<String>,
    pub(crate) specifier_template: String,
    pub(crate) strip_source_prefix: String,
}

pub(crate) fn validate_options(opts: &Options) -> Result<()> {
    helpers::build_globset(&opts.source_globs)
        .map_err(|error| anyhow::anyhow!("options.sourceGlobs: {error}"))?;
    Ok(())
}

pub(crate) fn findings(
    prepared: &PreparedCompanionImportPlan,
    facts: &dyn TsFactLookup,
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    let checks = prepared
        .checks
        .iter()
        .map(|check| CompanionImportSourceCheck {
            rel: check.rel.clone(),
            expected: check.expected.clone(),
            companions: Arc::clone(&check.companions),
        })
        .collect::<Vec<_>>();
    required_companion_imports::findings(
        &checks,
        &prepared.import_paths,
        &PreparedFacts { facts, sources },
    )
}

struct PreparedFacts<'a> {
    facts: &'a dyn TsFactLookup,
    sources: &'a SourceStore,
}

impl CompanionImportFacts for PreparedFacts<'_> {
    fn get_production_imports(&self, path: &Path) -> Option<&[ExtractedImport]> {
        self.facts.get_production_imports(path)
    }

    fn record_projection(&self) {
        if let Some(observer) = self.sources.observer() {
            observer.increment("companion_imports.literal_projections", 1);
        }
    }

    fn record_union(&self) {
        if let Some(observer) = self.sources.observer() {
            observer.increment("companion_imports.literal_unions", 1);
        }
    }
}

#[cfg(test)]
mod tests;
