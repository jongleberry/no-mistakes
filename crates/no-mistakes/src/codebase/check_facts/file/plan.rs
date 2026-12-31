use super::{CheckFactPlan, PlaywrightFactPlan, TsFileFacts};
use crate::codebase::ts_source::facts::{TsFactContext, TsFactPlan};
use std::path::Path;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

pub(in crate::codebase::check_facts) fn should_store_source(
    plan: &CheckFactPlan,
    path: &Path,
) -> bool {
    // React checks parse-error suppression before filtering target files.
    plan.source
        || (plan.raw_source
            && (plan.react
                || plan.graph.source
                || crate::codebase::check_facts::family_scope::applies(
                    &plan.raw_source_paths,
                    path,
                )))
}

/// Graph/check TS extract demand for one file. Playwright test files also need
/// import facts even when the shared plan did not request them.
pub(super) fn ts_extract_plan(
    root: &Path,
    plan: &CheckFactPlan,
    path: &Path,
    playwright: Option<&PlaywrightFactPlan>,
) -> TsFactPlan {
    let mut ts_plan = plan.collected_ts_plan();
    ts_plan.next_mappings |= playwright.is_some();
    ts_plan.source = plan.graph.source || should_store_source(plan, path);
    let executor_warning = plan
        .postgres_executor_warning_scans
        .iter()
        .any(|scan| scan.includes(root, path));
    ts_plan.call_sites = plan.requires_call_sites(path) || executor_warning;
    ts_plan.module_bindings |= executor_warning;
    ts_plan.call_arguments |= plan.requires_arguments(path);
    let low_sql = crate::codebase::postgres_analysis::identifier_plan::selected(root, path, plan);
    ts_plan.module_bindings |= low_sql;
    ts_plan.imports |= crate::codebase::postgres_analysis::identifier_plan::member_evidence(plan);
    ts_plan.imports |= plan.production_import_paths.contains(path);
    if playwright.is_some_and(|plan| plan.file(path).is_some()) {
        ts_plan.include(TsFactPlan::imports());
    }
    if !plan.graph.react
        && plan.react
        && !crate::codebase::check_facts::family_scope::applies(&plan.react_paths, path)
    {
        ts_plan.react = false;
    }
    if !plan.graph.queue_project
        && plan.queue
        && !crate::codebase::check_facts::family_scope::applies(&plan.queue_paths, path)
    {
        ts_plan.queue_project = false;
    }
    ts_plan.kafka_ts =
        (plan.queue || plan.graph.kafka_ts) && plan.graph_context.matches_kafka_ts(path);
    if plan.symbols
        && !crate::codebase::check_facts::family_scope::applies(&plan.symbols_paths, path)
    {
        ts_plan.symbols = plan.requires_graph_symbols();
        ts_plan.member_reads = false;
    }
    ts_plan
}

/// Context for the shared TS extract. Check-only queue factory names override
/// the graph context so `ts.queue_project` stays aligned with the check plan.
pub(super) fn ts_extract_context(root: &Path, plan: &CheckFactPlan) -> TsFactContext {
    let mut context = plan.graph_context.clone();
    context.root = root.to_path_buf();
    if plan.queue || plan.graph.queue_project {
        context.queue_project_factory_names = plan.queue_factory_names.clone();
        context.queue_factory_roles = plan.queue_factory_roles.clone();
    }
    context
}

pub(super) fn ts_source(source: Option<std::sync::Arc<str>>) -> TsFileFacts {
    TsFileFacts {
        source,
        ..TsFileFacts::default()
    }
}

/// Whether collection has work for `path`. The per-file collector and the staged
/// collector's gate both ask this, so a demand added to `requires_parse` reaches both.
pub(in crate::codebase::check_facts) fn requires_facts(
    root: &Path,
    plan: &CheckFactPlan,
    path: &Path,
    playwright: Option<&PlaywrightFactPlan>,
) -> bool {
    should_store_source(plan, path) || requires_parse(root, plan, path, playwright)
}

fn playwright_requires_parse(plan: &PlaywrightFactPlan, path: &Path) -> bool {
    crate::playwright::analysis::mount::is_config(path)
        || plan.file(path).is_some()
        || plan.contains_source(path)
}

pub(super) fn requires_parse(
    root: &Path,
    plan: &CheckFactPlan,
    path: &Path,
    playwright: Option<&PlaywrightFactPlan>,
) -> bool {
    scoped_rule_requires_parse(plan, path)
        || plan.requires_call_sites(path)
        || plan.production_import_paths.contains(path)
        || plan
            .postgres_executor_warning_scans
            .iter()
            .any(|scan| scan.includes(root, path))
        || plan
            .postgres_raw_sql_literal_scans
            .iter()
            .any(|scan| scan.includes(root, path))
        || plan.imports
        // A low-effort identifier rule sets `raw_source`, which would otherwise
        // skip every file outside its own scan. Embedded SQL profiles are read
        // by other rules and imported helpers, so each file needs its projection.
        || plan.needs_sql_program()
        || crate::codebase::postgres_analysis::identifier_plan::selected(root, path, plan)
        || plan.symbols
        || plan.react
        || plan.react_usages
        || plan.queue
        || plan.integration
        || plan
            .integration_runner_configs
            .as_ref()
            .is_some_and(|runner| runner.contains(path))
        || plan.dynamic_imports
        || plan.nextjs_caching
        || plan.nextjs_caching_low
        || plan.storybook
        || plan.server_route_client_boundary
        // Only the files `sqlRelations` or `kafka_ts` name need a parse for them.
        || !TsFactPlan {
            sql_relations: false,
            kafka_ts: false,
            ..plan.graph
        }
        .is_empty()
        || (plan.graph.sql_relations && plan.graph_context.sql_relation_targets.contains_key(path))
        || (plan.graph.kafka_ts && plan.graph_context.matches_kafka_ts(path))
        || plan.requires_arguments(path)
        || playwright.is_some_and(|plan| playwright_requires_parse(plan, path))
        || plan.source
        || (!plan.raw_source && playwright.is_none())
}

impl CheckFactPlan {
    pub(in crate::codebase::check_facts) fn accepts_script(&self, path: &Path) -> bool {
        crate::codebase::dependencies::extract::is_indexable(path) || self.component_script(path)
    }

    pub(super) fn component_script(&self, path: &Path) -> bool {
        crate::codebase::ts_source::is_component(path)
            && ((self.graph.function_calls || self.requires_call_sites(path))
                && self
                    .component_calls
                    .as_ref()
                    // Excluded owners can load included external scripts.
                    .is_some_and(|scope| !super::is_mdx_file(path) || scope.applies(path))
                || self.requires_arguments(path))
    }

    fn requires_arguments(&self, path: &Path) -> bool {
        self.graph.call_arguments
            || self
                .forbidden_call_arguments
                .as_ref()
                .is_some_and(|scope| scope.applies(path))
    }

    pub(crate) fn requires_tokens(&self, path: &Path) -> bool {
        self.test_body_paths.contains(path)
            || (self.baseline_ratchet
                && (self.embedded_sql || !self.sql_identifier_profiles.is_empty()))
            || self
                .complexity_paths
                .get(path)
                .is_some_and(|demand| demand.duplication)
    }
}

fn scoped_rule_requires_parse(plan: &CheckFactPlan, path: &Path) -> bool {
    plan.lint_suppression_paths.contains(path)
        || plan.nested_control_paths.contains(path)
        || plan.vitest_default_exclude_paths.contains(path)
        || plan.csp_allowed_origins_paths.contains(path)
        || plan.dynamodb_access_safety_scans.contains_key(path)
        || plan.complexity_paths.contains_key(path)
        || plan.test_body_paths.contains(path)
        || plan.test_reliability_paths.contains_key(path)
        || crate::codebase::postgres_analysis::identifier_plan::member_evidence(plan)
}

pub(super) fn needs_fixture_exports(plan: &CheckFactPlan, has_export: bool) -> bool {
    has_export && (plan.playwright_fixture_support || plan.playwright_test_flow)
}
