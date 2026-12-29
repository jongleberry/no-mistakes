use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_testing_engine::test_correspondence::{Check, Language, Options};
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub mod profiles;
mod python_sources;
pub use no_mistakes_testing_engine::ids::TEST_CORRESPONDENCE as RULE_ID;
pub(crate) use python_sources::python_source_directories;

pub(super) fn validate(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<Options>()?.validate()
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    let mut plan = GraphBuildPlan::default();
    let applications = config.rule_applications(RULE_ID);
    for application in &applications {
        let Ok(options) = application.strict_rule_options::<Options>() else {
            continue;
        };
        match options.language {
            Language::Rust => plan.rust_test_facts = true,
            Language::TypeScript if options.checks(Check::Subject) => {
                plan.include(GraphBuildPlan::imports_and_workspace());
                plan.value_import_selectors = true;
            }
            Language::Csharp => plan.dotnet = true,
            _ if !options.checks(Check::Subject) => {}
            Language::Swift => plan.swift = true,
            _ => {
                plan.language_frontends = true;
                plan.correspondence_frontends = true;
            }
        }
    }
    (!applications.is_empty()).then_some(plan)
}

/// Only the importers are scoped. Re-export hops may be outside the rule.
pub(crate) fn export_readers(
    root: &Path,
    config: &NoMistakesConfig,
    paths: &[PathBuf],
) -> Option<crate::fx::PathSet> {
    let mut readers = None;
    for rule in config.rule_applications(RULE_ID) {
        let options = rule.strict_rule_options::<Options>().ok()?;
        if options.language == Language::TypeScript && options.checks(Check::Subject) {
            let files = super::selected_rule_files(root, config, rule, paths).ok()?;
            readers
                .get_or_insert_with(crate::fx::PathSet::default)
                .extend(files);
        }
    }
    readers
}

pub(super) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    all_files: &[PathBuf],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    baselines: &mut dyn super::rule_set::CorrespondenceBaselines,
) -> Result<AnalysisDiagnostics> {
    let diagnostics = (super::rule_set::testing().test_correspondence.check)(
        root, config, graph, all_files, sources, baselines,
    )?;
    Ok(super::file_diagnostics::sorted(diagnostics))
}
