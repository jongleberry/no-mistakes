use super as rules;
use super::entrypoints::prepare_call_site_facts;
use super::{
    call_site_facts, candidate_index, inventory, markdown_dispatch, metadata,
    nextjs_redirect_destinations, rule_enabled, run_rule,
    suppress_rule_findings_with_sources_except, tsconfig_gate_coverage, RuleFinding,
};
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
mod allow_scope;
mod finalize;
mod handled;
mod next_config;
mod outcomes;
mod parallel;
mod projection;
mod source_demand;
mod special;
mod sql_demand;
mod timing;
pub use outcomes::{
    run_filesystem_rules_with_config_snapshot_catalog_sources_facts_and_suppression,
    run_filesystem_rules_with_config_snapshot_catalog_sources_facts_suppression_and_session,
};
use parallel::run_enabled_rules;
pub(super) use parallel::trace_rule;
pub(super) type ResultAccumulator = Mutex<Vec<(&'static str, Result<Vec<RuleFinding>>)>>;
pub(super) struct RuleRunInputs<'a> {
    root: &'a Path,
    config: &'a crate::config::v2::NoMistakesConfig,
    snapshot: &'a crate::codebase::ts_source::VisiblePathSnapshot,
    next_config_resolver: Option<&'a nextjs_redirect_destinations::PreparedConfigResolver<'a>>,
    vitest_catalog: Option<&'a super::super::PreparedVitestProjectCatalog>,
    sources: &'a std::sync::Arc<crate::codebase::ts_source::SourceStore>,
    facts: Option<&'a crate::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
    workflow_documents: Option<&'a crate::codebase::ci_workflows::PreparedWorkflowTopologyInputs>,
    tsconfig_gate_project_inputs: Option<&'a tsconfig_gate_coverage::ProjectSourceInputs>,
    config_path: Option<&'a Path>,
    all_files: &'a [PathBuf],
    candidates: &'a candidate_index::RuleCandidateIndex,
    markdown_facts: &'a super::super::markdown_facts::MarkdownFactMap,
    acc: &'a ResultAccumulator,
}
#[doc(hidden)]
#[derive(Clone)]
pub struct PreparedFilesystemRuleInputs<'a> {
    pub session: Option<&'a crate::codebase::analysis_session::AnalysisSession>,
    pub next_config_resolver: Option<&'a nextjs_redirect_destinations::PreparedConfigResolver<'a>>,
    pub snapshot: &'a crate::codebase::ts_source::VisiblePathSnapshot,
    pub vitest_catalog: Option<&'a super::super::PreparedVitestProjectCatalog>,
    pub sources: std::sync::Arc<crate::codebase::ts_source::SourceStore>,
    pub workflow_documents:
        Option<&'a crate::codebase::ci_workflows::PreparedWorkflowTopologyInputs>,
    pub tsconfig_gate_project_inputs: Option<&'a tsconfig_gate_coverage::ProjectSourceInputs>,
    pub config_path: Option<&'a Path>,
    /// The canonical graph, when this run built one.
    pub dependency_graph: Option<&'a crate::codebase::dependencies::graph::DepGraph>,
}
#[doc(hidden)]
pub fn run_filesystem_rules_with_config_snapshot_catalog_and_sources(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[PathBuf],
    prepared: PreparedFilesystemRuleInputs<'_>,
) -> Result<Vec<RuleFinding>> {
    let facts = prepare_call_site_facts(root, config, files, &prepared.sources, prepared.session)?;
    run_filesystem_rules_with_config_snapshot_catalog_sources_and_facts(
        root,
        config,
        files,
        prepared,
        facts.as_ref(),
    )
}
#[doc(hidden)]
pub fn run_filesystem_rules_with_config_snapshot_catalog_sources_and_facts(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[PathBuf],
    prepared: PreparedFilesystemRuleInputs<'_>,
    facts: Option<&crate::codebase::check_facts::CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    let owned_facts = if facts.is_none() && call_site_facts::requires_shared_facts(config) {
        prepare_call_site_facts(root, config, files, &prepared.sources, prepared.session)?
    } else {
        None
    };
    projection::run(
        root,
        config,
        files,
        prepared,
        facts.or(owned_facts.as_ref()),
    )
}
fn run_prepared_filesystem_rules(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[PathBuf],
    prepared: PreparedFilesystemRuleInputs<'_>,
    facts: Option<&crate::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    let PreparedFilesystemRuleInputs {
        session: _,
        snapshot,
        next_config_resolver,
        vitest_catalog,
        sources,
        workflow_documents,
        tsconfig_gate_project_inputs,
        config_path,
        dependency_graph: _,
    } = prepared;
    let scoped = allow_scope::config(root, config, files, snapshot, &sources)?;
    let config = scoped.as_ref();
    let acc = Mutex::new(Vec::new());
    let metadata_files = metadata::metadata_files(root, config, files, snapshot);
    let candidates = candidate_index::RuleCandidateIndex::prepare_with_inventory(
        root,
        config,
        files,
        &snapshot.tracked_paths_from(files),
        &metadata_files,
        Some(inventory::tracked_inventory_with_markdown_project_roots(
            root, config, snapshot,
        )?),
    )?;
    inventory::register_trusted_external_candidates(root, config, &candidates, &sources)?;
    let markdown_facts = markdown_dispatch::prepare(root, config, &candidates, &sources)?;
    run_enabled_rules(
        &RuleRunInputs {
            root,
            config,
            snapshot,
            next_config_resolver,
            vitest_catalog,
            sources: &sources,
            facts,
            defer_suppression,
            workflow_documents,
            tsconfig_gate_project_inputs,
            config_path,
            all_files: files,
            candidates: &candidates,
            markdown_facts: &markdown_facts,
            acc: &acc,
        },
        session,
    );
    let mut results = acc.into_inner().expect("mutex poisoned");
    results.sort_unstable_by_key(|(id, _)| *id);
    let mut findings = Vec::new();
    for (id, result) in results {
        if let Some(session) = session {
            session.capture_check_result(
                id,
                outcomes::register_demand(
                    root,
                    config,
                    id,
                    candidates.candidates(id),
                    facts,
                    &sources,
                    session,
                ),
            )?;
            findings.extend(
                session
                    .capture_check_result(id, result)?
                    .unwrap_or_default(),
            );
            outcomes::report_unresolved_vitest(config, id, vitest_catalog, session);
        } else {
            findings.extend(result?);
        }
    }
    if let Some(facts) = facts {
        outcomes::report_embedded_parse_failures(
            root,
            config,
            files,
            &facts.postgres().embedded_parse_failures,
            session,
        )?;
        findings.extend(
            super::super::postgres_unanalyzable_schema::diagnostics(root, config, files, facts)?
                .findings,
        );
    }
    finalize::suppress_and_finalize(root, &mut findings, sources.as_ref(), defer_suppression);
    Ok(findings)
}
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "execute/tests.rs"]
mod tests;
