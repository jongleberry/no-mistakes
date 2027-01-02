//! Per-function McCabe cyclomatic complexity rule (`complexity`).

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_metrics::{
    collect_ts_complexity, collect_ts_declarations, ComplexityOptions, FunctionComplexity,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod api;
mod inputs;
mod reexport_lines;
mod report;
mod structural_lines;

pub(crate) use reexport_lines::{
    collect as collect_reexport_lines, has_ambiguous_line_terminators,
};
pub(crate) use structural_lines::collect as collect_structural_lines;

pub use api::{analyze_complexity, ComplexityApiOptions};
#[doc(hidden)]
pub use inputs::{
    collect_inputs, is_rust_source, is_supported_source, is_ts_js_source,
    is_ts_js_source as is_ts_source, CollectedFileComplexity,
};
pub(crate) use no_mistakes_metrics::DeclarationSpan as TsDeclarationSpan;
pub use report::{collect_report, ComplexityReport, ComplexityUnanalyzableFile};

pub const RULE_ID: &str = "complexity";

/// Per-file complexity walk demand requested during the shared `oxc` parse pass.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ComplexityDemand {
    pub standard: bool,
    pub duplication: bool,
    pub optional_chaining: bool,
    pub declarations: bool,
    pub structural_lines: bool,
    pub reexport_lines: bool,
}

impl ComplexityDemand {
    pub fn include(&mut self, other: Self) {
        self.standard |= other.standard;
        self.duplication |= other.duplication;
        self.optional_chaining |= other.optional_chaining;
        self.declarations |= other.declarations;
        self.structural_lines |= other.structural_lines;
        self.reexport_lines |= other.reexport_lines;
    }

    pub fn for_optional_chaining(count_optional_chaining: bool) -> Self {
        Self {
            standard: !count_optional_chaining,
            duplication: false,
            optional_chaining: count_optional_chaining,
            declarations: false,
            structural_lines: false,
            reexport_lines: false,
        }
    }
}

/// Complexity facts collected during the single `oxc` AST pass for one TS/JS file.
#[derive(Debug, Clone, Default)]
#[doc(hidden)]
pub struct CollectedComplexity {
    pub structural_lines: Option<std::collections::BTreeSet<u32>>,
    pub reexport_lines: Option<std::collections::BTreeSet<u32>>,
    pub standard: Option<Vec<FunctionComplexity>>,
    pub duplication: Option<Vec<no_mistakes_metrics::duplication::SourceToken>>,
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
        structural_lines: demand
            .structural_lines
            .then(|| structural_lines::collect(program, source)),
        reexport_lines: demand
            .reexport_lines
            .then(|| reexport_lines::collect(program, source))
            .flatten(),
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
    if !config.rule_applications(RULE_ID).is_empty() {
        (super::rule_set::quality().metrics.add_complexity_demands)(
            root,
            config,
            files,
            session,
            &mut demand_map,
        )?;
    }
    super::crap::add_demands(root, config, files, session, &mut demand_map)?;
    super::coverage_patch::add_demands(root, config, files, session, &mut demand_map)?;
    super::duplication::add_demands(root, config, files, &mut demand_map)?;
    Ok(Arc::new(demand_map))
}

super::quality_metrics::registered_metrics_rule_entrypoints!(complexity_diagnostics_prepared);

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
