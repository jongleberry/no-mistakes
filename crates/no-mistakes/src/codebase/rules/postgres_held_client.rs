use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, ImportTarget, TsFactLookup};
use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use crate::fx::FxHashSet;
use anyhow::Result;
use no_mistakes_postgres_rules::held_client::options::{compile_options, Options};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

mod project;
mod project_bound;
#[cfg(test)]
mod project_bound_tests;
mod project_calls;
#[cfg(test)]
mod project_calls_tests;
mod project_facts;

pub use no_mistakes_postgres_rules::held_client::RULE_ID;

/// Collect checkout candidates once for all configured held-client rule instances.
pub fn checkout_methods(config: &NoMistakesConfig) -> std::sync::Arc<[String]> {
    config
        .rule_applications(RULE_ID)
        .iter()
        .flat_map(|rule| rule.rule_options::<Options>().checkout_methods)
        .collect()
}

pub(crate) fn validate_options(rule: &RuleDef) -> Result<()> {
    let options = rule.strict_rule_options::<Options>()?;
    compile_options(&options).map(drop)
}

pub(crate) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return Ok(diagnostics);
    }
    let root = normalize_path(root);
    let sources = session
        .and_then(|session| session.existing_sources_for(&root))
        .unwrap_or_else(|| super::source_store_for_files(facts.graph_file_universe()));
    let projected = project::project_graph(&root, graph, facts);
    for application in applications {
        let options = application.try_rule_options::<Options>()?;
        let compiled = compile_options(&options)?;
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
        let findings = no_mistakes_postgres_rules::held_client::check_audited(
            &projected.project,
            &compiled,
            &selected_ids,
            application.message.as_deref(),
            (!options.allow_modules.is_empty() && audit.audit.reports_unused())
                .then_some(&audit.audit.usage),
        );
        diagnostics.findings.extend(findings);
        for path in super::selected_rule_files(&root, config, application, &facts.files)? {
            let Some(sites) = facts.postgres().held.get(&path) else {
                continue;
            };
            let sites = match sites {
                Ok(sites) => sites,
                Err(error) => {
                    diagnostics.unanalyzable(
                        config.effective_rule_analysis(application)?.unanalyzable,
                        no_mistakes_rule_kernel::finding::RuleFinding {
                            rule: RULE_ID.into(),
                            file: crate::codebase::ts_source::relative_slash_path(&root, &path),
                            line: 1,
                            message: error.clone(),
                            import: None,
                            target: Some("unanalyzable".into()),
                            causes: Vec::new(),
                            uncovered_lines: Vec::new(),
                        },
                    );
                    continue;
                }
            };
            for site in sites {
                let (target, body) = match &site.external {
                    Some(module) if compiled.is_external_module(module) && !options.allow_modules.contains(module) =>
                        ("external-call", "Release the SQLx connection before awaiting external I/O"),
                    Some(_) => continue,
                    None => ("held-pool-query", "Reuse the held SQLx connection to avoid waiting for a second connection from the same pool"),
                };
                diagnostics
                    .findings
                    .push(no_mistakes_rule_kernel::finding::RuleFinding {
                        rule: RULE_ID.into(),
                        file: crate::codebase::ts_source::relative_slash_path(&root, &path),
                        line: site.line,
                        message: application
                            .message
                            .as_ref()
                            .map_or_else(|| body.into(), |m| format!("{m}: {body}")),
                        import: Some(site.callee.clone()),
                        target: Some(target.into()),
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                    });
            }
        }
        if graph.parse_errors().next().is_none() {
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
                crate::codebase::dependencies::extract::is_indexable,
            )?);
        }
    }
    diagnostics.findings.sort();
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
        if let (Some(tf), Some(targets)) =
            (facts.get_ts_facts(&file), graph.import_targets.get(&file))
        {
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
