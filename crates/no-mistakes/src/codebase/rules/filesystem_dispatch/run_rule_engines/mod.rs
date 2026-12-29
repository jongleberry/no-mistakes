use super::run_rule::RunRuleRequest;
use super::{
    complexity, coverage_patch, crap, csp_allowed_origins, duplication, dynamodb_access_safety,
    nested_controls, postgres_explain_write_rollback, postgres_lock_reason,
    vitest_default_excludes, vitest_project_policy, Result, RuleFinding, COMPLEXITY,
    COVERAGE_PATCH, CRAP, CSP_ALLOWED_ORIGINS, DUPLICATION, DYNAMODB_ACCESS_SAFETY,
    POSTGRES_EXPLAIN_WRITE_ROLLBACK, POSTGRES_LOCK_REASON, REACT_NO_NESTED_BUTTONS_AND_LINKS,
    VITEST_DEFAULT_EXCLUDES, VITEST_PROJECT_POLICY,
};
use crate::codebase::rules::{
    production_dependency_declarations, test_no_duplicate_bodies, test_no_skips,
};

mod deferred;
mod postgres;
mod sourced;
mod sourced_actions;

pub(super) fn run(request: RunRuleRequest<'_>) -> Result<Vec<RuleFinding>> {
    let RunRuleRequest {
        rule_id,
        fallback,
        root,
        config,
        files,
        snapshot,
        sources,
        facts,
        defer_suppression,
        session,
        ..
    } = request;
    if rule_id == REACT_NO_NESTED_BUTTONS_AND_LINKS {
        return nested_controls::check_prepared(root, config, files, facts, sources, session);
    }
    if rule_id == VITEST_DEFAULT_EXCLUDES {
        return vitest_default_excludes::check_prepared(
            root, config, files, facts, sources, session,
        );
    }
    if rule_id == CSP_ALLOWED_ORIGINS {
        return csp_allowed_origins::check_prepared(root, config, files, facts, sources, session);
    }
    if rule_id == DYNAMODB_ACCESS_SAFETY {
        return dynamodb_access_safety::diagnostics_prepared(
            root,
            config,
            files,
            facts,
            sources,
            session,
            defer_suppression,
        )
        .map(|d| d.findings);
    }
    if rule_id == DUPLICATION {
        return duplication::diagnostics_prepared(
            root,
            config,
            files,
            facts,
            sources,
            session,
            defer_suppression,
        )
        .map(|output| output.findings);
    }
    if rule_id == COVERAGE_PATCH {
        return coverage_patch::diagnostics_prepared(
            root,
            config,
            files,
            facts,
            sources,
            session,
            defer_suppression,
        )
        .map(|output| output.findings);
    }
    if rule_id == CRAP {
        return crap::diagnostics_prepared(
            root,
            config,
            files,
            facts,
            sources,
            session,
            defer_suppression,
        )
        .map(|diagnostics| diagnostics.findings);
    }
    if rule_id == COMPLEXITY {
        return complexity::check_prepared(root, config, files, facts, sources, session);
    }
    if rule_id == test_no_duplicate_bodies::RULE_ID {
        return test_no_duplicate_bodies::check_prepared(
            root,
            config,
            files,
            facts,
            sources,
            session,
            defer_suppression,
        );
    }
    if rule_id == test_no_skips::RULE_ID {
        return test_no_skips::check_prepared(
            root,
            config,
            files,
            sources,
            session,
            defer_suppression,
        );
    }
    if rule_id == VITEST_PROJECT_POLICY {
        return vitest_project_policy::check_with_files_and_sources(
            root,
            config,
            &snapshot.paths_for(root),
            sources,
        );
    }
    if rule_id == POSTGRES_EXPLAIN_WRITE_ROLLBACK {
        return postgres_explain_write_rollback::diagnostics_with_files_sources_and_facts(
            root, config, files, sources, facts, false,
        )
        .map(|diagnostics| diagnostics.findings);
    }
    if rule_id == POSTGRES_LOCK_REASON {
        return postgres_lock_reason::diagnostics_with_files_sources_and_facts(
            root,
            config,
            files,
            sources,
            facts,
            defer_suppression,
        )
        .map(|diagnostics| diagnostics.findings);
    }
    if rule_id == production_dependency_declarations::RULE_ID {
        return production_dependency_declarations::check_with_files_sources_and_facts(
            root,
            config,
            files,
            sources,
            facts.map(|facts| facts as &dyn crate::codebase::dependencies::graph::TsFactLookup),
            request
                .next_config_resolver
                .expect("request boundary prepares project imports")
                .project_imports(),
        );
    }
    let scope = request
        .next_config_resolver
        .and_then(|resolver| resolver.imports());
    if let Some(out) = postgres::run(rule_id, root, config, files, sources, facts, scope.as_ref()) {
        return out;
    }
    if let Some(out) = deferred::run(rule_id, root, config, files, sources, defer_suppression) {
        return out;
    }
    if let Some(out) = sourced::run(
        rule_id,
        root,
        config,
        files,
        sources,
        facts,
        defer_suppression,
        session,
        snapshot,
    ) {
        return out;
    }
    fallback(root, config, files)
}

#[cfg(feature = "test-support")]
pub use sourced::run as run_sourced;
