//! Check `gh api` argument arrays across JS/TS wrappers and shell/workflow quoting.

use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::rules::no_single_enqueue_in_loop::modules::{resolve_modules, ModuleCatalog};
use crate::codebase::rules::{self, path_filter::GlobMatcher};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::{bail, Result};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::Path;

mod argv;
pub(in crate::codebase::rules) mod options;
mod shell_scan;
mod summary;
mod ts_scan;
mod ts_scan_args;
mod ts_scan_consts;

pub const RULE_ID: &str = "gh-api-argument-safety";

#[doc(hidden)]
pub fn demands_analysis(config: &NoMistakesConfig) -> bool {
    !config.rule_applications(RULE_ID).is_empty()
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    demands_analysis(config).then(|| GraphBuildPlan {
        calls: true,
        imports: true,
        ..GraphBuildPlan::default()
    })
}

pub(in crate::codebase::rules) fn validate_rule(
    rule: &RuleDef,
    _context: &super::validate_options::ValidationContext<'_>,
) -> Result<()> {
    let opts: options::Options = rule.strict_rule_options()?;
    options::compile_options(&opts).map(drop)
}

pub(crate) fn check_with_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    sources: Option<&SourceStore>,
    catalog: Option<ModuleCatalog<'_>>,
) -> Result<AnalysisDiagnostics> {
    let apps = config.rule_applications(RULE_ID);
    if apps.is_empty() {
        return Ok(AnalysisDiagnostics::default());
    }
    let Some(graph) = graph else {
        bail!("{RULE_ID} requires the canonical call graph");
    };
    let root = normalize_path(root);
    let owned_sources;
    let sources = match sources {
        Some(store) => store,
        None => {
            owned_sources = rules::source_access::complete_source_store_for_files(facts.files());
            &owned_sources
        }
    };
    let mut prepared = Vec::with_capacity(apps.len());
    for app in apps {
        let policy = config.effective_rule_analysis(app)?.unanalyzable;
        let opts: options::Options = app.try_rule_options()?;
        let compiled = options::compile_options(&opts)?;
        prepared.push((app, policy, compiled));
    }
    let specifiers = prepared
        .iter()
        .flat_map(|(_, _, opts)| opts.wrappers.iter().map(|w| w.module.clone()));
    let tsconfig_catalog = catalog.as_ref().map(|c| c.catalog);
    let resolved_modules = resolve_modules(&root, specifiers, facts, catalog)?;
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut resolver = summary::WrapperResolver::new(
        &root,
        sources,
        tsconfig_catalog,
        facts.graph_file_universe(),
    );
    for (app, policy, opts) in &prepared {
        let selected = rules::selected_rule_files(&root, config, app, facts.files())?;
        let app_exclude = GlobMatcher::new(&app.exclude, "gh-api-argument-safety exclude")?;
        let ts_ctx = ts_scan::TsScanCtx {
            root: &root,
            sources,
            graph,
            resolved_modules: &resolved_modules,
            options: opts,
            rule_message: app.message.as_deref(),
            policy: *policy,
        };
        for file in &selected {
            if is_js_ts_file(file) {
                ts_scan::scan_file(&ts_ctx, &mut resolver, file, &mut diagnostics);
            }
        }
        diagnostics.append(shell_scan::scan_shell_and_workflows(
            &root,
            sources,
            &selected,
            opts,
            app.message.as_deref(),
            &app_exclude,
            *policy,
        ));
    }
    rules::sort_findings(&mut diagnostics.findings);
    diagnostics.findings.dedup();
    rules::sort_findings(&mut diagnostics.advisories);
    diagnostics.advisories.dedup();
    Ok(diagnostics)
}

fn is_js_ts_file(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(e, "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs")
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
