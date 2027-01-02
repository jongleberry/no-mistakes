use super::super::{CheckFactPlan, PlaywrightFactPlan};
use std::path::Path;

pub(super) fn playwright_requires_parse(plan: &PlaywrightFactPlan, path: &Path) -> bool {
    crate::playwright::analysis::mount::is_config(path)
        || no_mistakes_playwright::sveltekit::is_config_file(path)
        || plan.file(path).is_some()
        || plan.contains_source(path)
}

impl CheckFactPlan {
    pub(in crate::codebase::check_facts) fn accepts_script(&self, path: &Path) -> bool {
        crate::codebase::dependencies::extract::is_indexable(path) || self.component_script(path)
    }

    pub(in crate::codebase::check_facts::file) fn component_script(&self, path: &Path) -> bool {
        crate::codebase::ts_source::is_component(path)
            && ((self.graph.function_calls || self.requires_call_sites(path))
                && self
                    .component_calls
                    .as_ref()
                    // Excluded owners can load included external scripts.
                    .is_some_and(|scope| {
                        !super::super::super::is_mdx_file(path) || scope.applies(path)
                    })
                || self.requires_arguments(path))
    }

    pub(in crate::codebase::check_facts::file) fn requires_arguments(&self, path: &Path) -> bool {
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

pub(in crate::codebase::check_facts::file) fn scoped_rule_requires_parse(
    plan: &CheckFactPlan,
    path: &Path,
) -> bool {
    plan.lint_suppression_paths.contains(path)
        || plan.retry_idempotency
        || plan.nested_control_paths.contains(path)
        || plan.shared_pending_id_paths.contains(path)
        || plan.vitest_default_exclude_paths.contains(path)
        || plan.csp_allowed_origins_paths.contains(path)
        || plan.dynamodb_access_safety_scans.contains_key(path)
        || plan.complexity_paths.contains_key(path)
        || plan.test_body_paths.contains(path)
        || plan.test_reliability_paths.contains_key(path)
        || crate::codebase::postgres_analysis::identifier_plan::member_evidence(plan)
}

pub(in crate::codebase::check_facts::file) fn needs_fixture_exports(
    plan: &CheckFactPlan,
    has_export: bool,
) -> bool {
    has_export && (plan.playwright_fixture_support || plan.playwright_test_flow)
}
