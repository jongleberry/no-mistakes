use super::PreparedCompanionImportPlan;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::required_companion_imports::{self, CompanionImportFacts};
use no_mistakes_ts_facts::extract::ExtractedImport;
use std::path::Path;

pub(super) fn findings(
    prepared: &PreparedCompanionImportPlan,
    facts: &dyn TsFactLookup,
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    required_companion_imports::findings(
        &prepared.checks,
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
