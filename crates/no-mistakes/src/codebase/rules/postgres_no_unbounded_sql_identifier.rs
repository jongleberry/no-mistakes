//! Cross-file env/config identifier interpolations without a finite validator.
use super::postgres_sql_cross_file::{
    count, finding, identifier_sources, is_process_env, is_process_specifier, scans_identifier,
    sql_calls, unique_export, unique_namespace_member, walk_expression, Bindings, Provenance,
    RegistryRoutes, SqlCall,
};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::extract::ValueExpression;
use crate::codebase::dependencies::graph::{DepGraph, TsFactLookup};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;
pub use no_mistakes_postgres_rules::no_unbounded_sql_identifier::RULE_ID;

pub(crate) fn check_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Result<Vec<RuleFinding>> {
    let normalized = crate::codebase::ts_resolver::normalize_path(root);
    let root = normalized.as_path();
    let mut findings = Vec::new();
    for (index, application) in config.rule_application_entries(RULE_ID) {
        let policy = config.effective_rule_analysis(application)?;
        if policy.effort == crate::config::v2::Effort::Low {
            findings.extend(super::postgres_sql_cross_file::low::check(
                root,
                config,
                application,
                index,
                facts,
                RULE_ID,
            )?);
        } else {
            findings.extend(application::check(
                root,
                config,
                application,
                index,
                graph.expect("postgres-no-unbounded-sql-identifier requires canonical graph"),
                facts,
                sources,
            )?);
        }
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

fn scan(
    root: &Path,
    opts: &super::postgres_sql_cross_file::CompiledOptions,
    graph: &DepGraph,
    facts: &CheckFactMap,
    calls: &[SqlCall<'_>],
    returns: &super::postgres_sql_cross_file::IdentifierReturns,
    analysis: application::Analysis<'_>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    let mut candidates = 0;
    let mut sinks = 0;
    let helper_proof = closed::helper_proof(graph, opts, facts);
    let bindings = Bindings::with_calls(facts, calls)
        .with_graph(graph)
        .with_trusted_tags(&opts.embedded.trusted_sql_tags)
        .with_numeric_parameter_bounds()
        .with_identifier_returns(returns)
        .with_helper_proof(&helper_proof);
    let mut fragment_proofs = fragments::Proofs::new(graph, opts, facts, &bindings);
    let catalog_proof = catalogs::CatalogProof::new(graph, facts, &bindings);
    let mut detached = super::postgres_sql_cross_file::DetachedTemplateBinds::new(&bindings);
    // In-scope Rust files come only from the graph universe: paths collected
    // from call records would skip the rule's `exclude`/`projects` filtering.
    let mut rust_files = std::collections::BTreeSet::new();
    for path in facts.graph_file_universe() {
        if path.extension().is_none_or(|extension| extension != "rs")
            || !opts.includes(&crate::codebase::ts_source::relative_slash_path(root, path))
            || !analysis.filter.is_match(path)
        {
            continue;
        }
        rust_files.insert(path.clone());
    }
    for file in rust_files {
        candidates += 1;
        let executions = facts
            .embedded_sql(&file, &opts.embedded)
            .map(|sql| sql.rust_sql_executions.as_slice())
            .unwrap_or(&[]);
        let found = rust::findings(root, &file, executions);
        sinks += found.len() as u64;
        findings.extend(found);
    }
    for call in calls {
        if !analysis.filter.is_match(&call.file) {
            continue;
        }
        if call.file.extension().is_some_and(|extension| extension == "rs") {
            continue;
        }
        candidates += 1;
        if let Some(Provenance::Reference { name, .. }) = detached.detached(call) {
            sinks += 1;
            findings.push(finding(
                root, RULE_ID, &call.file, call.call.line,
                format!("SQL text from `{name}.text` loses its bind values in this executor call. Pass the same immutable builder’s `.values` as the second argument, or pass the builder directly. Parameterized SQL text requires its matching values."),
                Some(name.clone()), Some(name),
            ));
            continue;
        }
        for provenance in partial::sources(graph, opts, facts, call, &bindings) {
            if matches!(provenance, Provenance::UnresolvedHelper) {
                analysis.unresolved(root, opts, call, &mut findings);
                continue;
            }
            if closed::proven(graph, opts, facts, &bindings, call, &provenance)
                || catalog_proof.proven(call, &provenance)
                || closed_calls::proven(graph, opts, facts, &bindings, call, &provenance)
                || fragment_proofs.proven(call, &provenance)
            {
                continue;
            }
            if let Provenance::Reference {
                name,
                scope,
                offset,
                members,
            } = &provenance
            {
                if bindings.env_alias(&call.file, *scope, name, *offset)
                    || bindings.member_flows_unbounded(&call.file, *scope, name, *offset, members)
                    || (!bindings.row_member_overwritten(
                        &call.file, *scope, name, *offset, members, call.span,
                    ) && bindings.query_projection(&call.file, *scope, name, *offset))
                {
                    sinks += 1;
                    findings.push(message(root, call, name, Some(name.clone())));
                    continue;
                }
                if facts.get_ts_facts(&call.file).is_some_and(|ts| {
                    ts.value_flow.identifiers.mutated_each_parameters.get(scope)
                        .is_some_and(|names| names.contains(name))
                }) {
                    analysis.unresolved_mutated_row(root, opts, call, &mut findings);
                    continue;
                }
            }
            if let Provenance::Reference {
                name,
                scope,
                members,
                ..
            } = &provenance
            {
                if bindings.closed_member(&call.file, *scope, name, members)
                    || bindings.closed_parameter(&call.file, *scope, name)
                {
                    continue;
                }
            }
            if let Some(finding) =
                identifier_finding(root, graph, facts, &bindings.routes, call, &provenance)
            {
                sinks += 1;
                findings.push(finding);
            }
        }
    }
    count("postgres.unbounded_sql_identifier.candidates", candidates);
    count("postgres.unbounded_sql_identifier.sinks", sinks);
    findings
}

mod application;
mod findings;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
use findings::{identifier_finding, message};
pub(super) use no_mistakes_postgres_rules::no_unbounded_sql_identifier::diagnostic_message;
mod catalogs;
mod closed;
mod closed_calls;
mod local_sources;
use local_sources::{
    imported_unbounded, local_env_alias, parameter, query_result_binding, shadowed_process,
};

mod fragments;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod fragments_tests;

mod partial;
mod rust;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod rust_tests;
pub(crate) use rust::record_input_failures;
