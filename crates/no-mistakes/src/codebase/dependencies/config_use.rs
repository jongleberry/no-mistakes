//! Which files link to the same targets under any tsconfig. A broken config
//! above such a file cannot hide it from the importers of a target.

use super::graph::{vitest_import_calls, TsFactLookup};
use crate::codebase::ts_resolver::{specifier_reads_config, VisiblePathLookup};
use crate::codebase::ts_source::facts::{TsFactPlan, TsFileFacts};
use std::path::Path;

#[derive(Default)]
pub struct ConfigUse<'a> {
    /// A lost alias can change the links of these files, or nothing proves that
    /// it cannot.
    pub dependent: Vec<&'a Path>,
    /// No link of these files reads a config.
    pub independent: Vec<&'a Path>,
}

/// Split `files` by the specifiers in `facts`. `plan` is what the report itself
/// asks for: facts that another report of a batch added must not change it.
pub fn split_by_config_use<'a>(
    files: impl Iterator<Item = &'a Path>,
    facts: Option<&dyn TsFactLookup>,
    plan: TsFactPlan,
    visible: &dyn VisiblePathLookup,
) -> ConfigUse<'a> {
    let required = TsFactPlan {
        imports: true,
        ..TsFactPlan::default()
    };
    let facts = facts.filter(|_| plan.covers(required));
    let mut split = ConfigUse::default();
    let mut injected = std::collections::BTreeSet::new();
    for file in files {
        let known = facts
            .filter(|facts| facts.covers_ts_fact_plan_for_path(file, required))
            .and_then(|facts| facts.get_ts_facts(file));
        if let Some(facts) = known {
            for (_, _, source) in &facts.namespaces.injected_paths {
                injected.insert(source.as_str());
            }
        }
        if known.is_some_and(|facts| !reads_config(facts, file, visible)) {
            split.independent.push(file);
        } else {
            split.dependent.push(file);
        }
    }
    // Injected paths resolve relative to the caller lending its require.
    if !injected.is_empty() {
        split.independent.retain(|file| {
            if injected
                .iter()
                .any(|source| specifier_reads_config(source, file, visible))
            {
                split.dependent.push(file);
                false
            } else {
                true
            }
        });
    }
    split
}

fn reads_config(facts: &TsFileFacts, file: &Path, visible: &dyn VisiblePathLookup) -> bool {
    if facts.parse_error.is_some() || facts.operational_error.is_some() {
        return true;
    }
    let imports = facts.imports.iter().chain(&facts.namespaces.import_equals);
    imports
        .map(|import| import.specifier.as_str())
        .chain(
            vitest_import_calls(facts)
                .into_iter()
                .map(|call| call.specifier),
        )
        .any(|source| specifier_reads_config(source, file, visible))
        || facts
            .namespaces
            .import_meta_globs
            .iter()
            .any(|glob| !glob.alias_inputs.is_empty())
}
