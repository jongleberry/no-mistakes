use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ImportTarget, TsFactLookup};
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_core::fx::FxHashSet;
use no_mistakes_postgres_rules::held_client::{check_audited, options as held};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

mod native_sites;
mod options;
pub(super) mod project;
mod project_bound;
#[cfg(test)]
mod project_bound_tests;
mod project_calls;
#[cfg(test)]
mod project_calls_tests;
mod project_facts;
mod project_facts_bun;
mod project_fields;
mod project_targets;
mod project_types;
mod rust_sites;

pub(crate) use self::options::validate_options;
pub use self::options::{checkout_methods, factory_end_groups};
pub use no_mistakes_postgres_rules::held_client::RULE_ID;

pub(crate) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    session: Option<&AnalysisSession>,
    projection: &no_mistakes_core::codebase::rules::rule_set::PostgresGraphProjection,
) -> Result<AnalysisDiagnostics> {
    let applications = config.rule_applications(RULE_ID);
    let mut diagnostics = AnalysisDiagnostics::default();
    if applications.is_empty() {
        return Ok(diagnostics);
    }
    let root = normalize_path(root);
    let sources = session
        .and_then(|session| session.existing_sources_for(&root))
        .unwrap_or_else(|| super::source_store_for_files(facts.graph_file_universe()));
    let projected = project::projected_graph(projection, &root, graph, facts);
    for application in applications {
        let options = application.try_rule_options::<held::Options>()?;
        let mut compiled = held::compile_options(&options)?;
        let named = compiled.transaction_helpers.len() + compiled.transaction_factories.len() > 0;
        if let Some(session) = session.filter(|_| named) {
            let workspace = session.workspace(&root);
            let visible: FxHashSet<_> = facts.graph_file_universe().iter().cloned().collect();
            let resolve = |module: &str| {
                let file = workspace.resolve_specifier_from_visible(module, &visible)?;
                Some(relative_slash_path(&root, &file))
            };
            // A workspace package need not be imported by its public name.
            options::add_workspace_entries(&mut compiled.transaction_helpers, &resolve);
            options::add_workspace_entries(&mut compiled.transaction_factories, &resolve);
        }
        let selected_paths =
            super::selected_rule_files(&root, config, application, facts.graph_file_universe())?;
        if let Some(session) = session {
            register_failed_helper_inputs(graph, facts, &selected_paths, session);
        }
        let audit = super::allow_audit::ExceptionAudit::new(
            &root,
            config,
            application,
            &sources,
            "allowModules",
            &options.allow_modules,
        );
        let selected_ids: FxHashSet<_> = selected_paths
            .iter()
            .filter_map(|path| projected.file_id(&normalize_path(path)))
            .collect();
        let usage = (!options.allow_modules.is_empty() && audit.audit.reports_unused())
            .then_some(&audit.audit.usage);
        let policy = config.effective_rule_analysis(application)?.unanalyzable;
        for finding in check_audited(
            &projected.project,
            &compiled,
            &selected_ids,
            application.message.as_deref(),
            usage,
        ) {
            if finding.target.as_deref() == Some("unanalyzable") {
                diagnostics.unanalyzable(policy, finding);
            } else {
                diagnostics.findings.push(finding);
            }
        }
        let rust_complete = rust_sites::collect(
            &root,
            config,
            application,
            &compiled,
            usage,
            facts,
            &mut diagnostics,
        )?;
        let native_complete = native_sites::collect(
            &root,
            config,
            application,
            &compiled,
            usage,
            facts,
            &mut diagnostics,
        )?;
        if rust_complete && native_complete && graph.parse_errors().next().is_none() {
            for path in &selected_paths {
                if projected.file_id(&normalize_path(path)).is_some() {
                    audit.checked(path);
                }
            }
            diagnostics.findings.extend(audit.finish_application(
                &root,
                config,
                application,
                &sources,
                session,
                no_mistakes_core::codebase::dependencies::extract::is_indexable,
            )?);
        }
    }
    diagnostics.findings.sort();
    diagnostics.advisories.sort();
    Ok(diagnostics)
}

fn register_failed_helper_inputs(
    graph: &DepGraph,
    facts: &CheckFactMap,
    selected: &[PathBuf],
    session: &AnalysisSession,
) {
    if graph.parse_errors().next().is_none() {
        return;
    }
    let mut visited = FxHashSet::default();
    let mut queue: VecDeque<PathBuf> = selected.iter().map(|p| normalize_path(p)).collect();
    let mut failed = Vec::new();
    while let Some(file) = queue.pop_front() {
        if !visited.insert(file.clone()) {
            continue;
        }
        if let Some(error) = graph.parse_error(&file) {
            session.record_check_source_failure(&file, error);
            failed.push(file);
            continue;
        }
        if let (Some(tf), Some(targets)) = (
            facts.get_ts_facts(&file),
            graph.import_targets.get(file.as_path()),
        ) {
            let runtime_specs = tf
                .imported_bindings
                .iter()
                .chain(tf.value_flow.commonjs_imported_bindings.iter())
                .filter(|b| !b.is_type_only)
                .map(|b| b.specifier.as_str())
                .chain(
                    tf.exported_bindings
                        .iter()
                        .filter_map(|e| e.specifier.as_deref()),
                )
                .chain(tf.star_reexport_specifiers.iter().map(String::as_str));
            for spec in runtime_specs {
                if let Some(ImportTarget::File(next)) = targets.get(spec) {
                    let norm = normalize_path(next);
                    if !visited.contains(&norm) {
                        queue.push_back(norm);
                    }
                }
            }
        }
        for site in graph.call_sites_in_file(&file) {
            for source in graph.failed_call_sources(site) {
                let norm = normalize_path(source);
                if !visited.contains(&norm) {
                    queue.push_back(norm);
                }
            }
        }
    }
    if !failed.is_empty() {
        session.register_check_demand(RULE_ID, failed);
    }
}
