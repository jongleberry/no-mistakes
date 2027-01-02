fn configure_body_bounds(config: &NoMistakesConfig, plan: &mut no_mistakes_core::codebase::check_facts::CheckFactPlan) {
    plan.postgres_body_bounds |= body_bounds_requested(config);
}

pub(super) fn body_bounds_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-bounded-statements")
        .iter()
        .any(|rule| no_mistakes_core::codebase::rules::postgres_bounded_statements::body_bounds_requested(&rule.options))
}
