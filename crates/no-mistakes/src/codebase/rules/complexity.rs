//! Per-function McCabe cyclomatic complexity rule (`complexity`).

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_metrics::{
    collect_ts_complexity, collect_ts_declarations, ComplexityOptions, FunctionComplexity,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod api;
mod evaluate;
mod options;
mod report;

pub use api::{analyze_complexity, ComplexityApiOptions};
pub(crate) use no_mistakes_metrics::DeclarationSpan as TsDeclarationSpan;
pub(super) use evaluate::collect_inputs;
pub use evaluate::{diagnostics_prepared, diagnostics_with_files};
pub(super) use options::validate_options;
use options::{applications, is_ts_js_source};
pub(super) use options::{is_supported_source, is_ts_js_source as is_ts_source};
pub use report::{collect_report, ComplexityReport, ComplexityUnanalyzableFile};

pub const RULE_ID: &str = "complexity";

/// Per-file complexity walk demand requested during the shared `oxc` parse pass.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ComplexityDemand {
    pub standard: bool,
    pub duplication: bool,
    pub optional_chaining: bool,
    pub declarations: bool,
}

impl ComplexityDemand {
    pub fn include(&mut self, other: Self) {
        self.standard |= other.standard;
        self.duplication |= other.duplication;
        self.optional_chaining |= other.optional_chaining;
        self.declarations |= other.declarations;
    }

    pub fn for_optional_chaining(count_optional_chaining: bool) -> Self {
        Self {
            standard: !count_optional_chaining,
            duplication: false,
            optional_chaining: count_optional_chaining,
            declarations: false,
        }
    }
}

/// Complexity facts collected during the single `oxc` AST pass for one TS/JS file.
#[derive(Debug, Clone, Default)]
pub(crate) struct CollectedComplexity {
    pub(crate) standard: Option<Vec<FunctionComplexity>>,
    pub(crate) duplication: Option<Vec<no_mistakes_metrics::duplication::SourceToken>>,
    pub(crate) optional_chaining: Option<Vec<FunctionComplexity>>,
    pub(crate) declarations: Option<Vec<TsDeclarationSpan>>,
}

pub(crate) fn collect_for_plan(
    root: &Path,
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    plan: &CheckFactPlan,
) -> CollectedComplexity {
    let Some(demand) = plan.complexity_paths.get(path) else {
        return CollectedComplexity::default();
    };
    let rel = relative_slash_path(root, path);
    let standard = demand.standard.then(|| {
        collect_ts_complexity(
            program,
            source,
            &rel,
            ComplexityOptions {
                count_optional_chaining: false,
            },
        )
    });
    let optional_chaining = demand.optional_chaining.then(|| {
        collect_ts_complexity(
            program,
            source,
            &rel,
            ComplexityOptions {
                count_optional_chaining: true,
            },
        )
    });
    let duplication = demand
        .duplication
        .then(|| {
            crate::ast::with_cached_tokens(path, program, |tokens| {
                no_mistakes_metrics::duplication::collect_tokens(program, source, tokens)
            })
        })
        .flatten();
    let declarations = demand
        .declarations
        .then(|| collect_ts_declarations(program, source));
    CollectedComplexity {
        duplication,
        standard,
        optional_chaining,
        declarations,
    }
}

#[doc(hidden)]
pub fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    session: Option<&AnalysisSession>,
) -> Result<Arc<BTreeMap<PathBuf, ComplexityDemand>>> {
    let mut demand_map: BTreeMap<PathBuf, ComplexityDemand> = BTreeMap::new();
    for app in applications(root, config, files)? {
        let demand = ComplexityDemand::for_optional_chaining(app.options.count_optional_chaining);
        for path in app.target_files {
            if is_ts_js_source(&path) {
                demand_map.entry(path).or_default().include(demand);
            }
        }
    }
    super::crap::add_demands(root, config, files, session, &mut demand_map)?;
    super::coverage_patch::add_demands(root, config, files, session, &mut demand_map)?;
    super::duplication::add_demands(root, config, files, &mut demand_map)?;
    Ok(Arc::new(demand_map))
}

/// Check configured TS/JS and Rust files for functions exceeding cyclomatic complexity limits.
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files(root, config, files).map(|diagnostics| diagnostics.findings)
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(root, config, files, facts, sources, session, true)
        .map(|diagnostics| diagnostics.findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
