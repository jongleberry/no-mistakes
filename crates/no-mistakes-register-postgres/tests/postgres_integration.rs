ctor::declarative::ctor! {
    // SAFETY: Integration test binary registers immutable static hook tables once at startup.
    #[ctor(unsafe)]
    fn register_postgres_for_integration_tests() {
        no_mistakes_core::codebase::postgres_analysis::register(
            &no_mistakes_register_postgres::ANALYSIS_HOOKS,
        );
        no_mistakes_core::codebase::rules::rule_set::install_postgres_for_test(
            &no_mistakes_register_postgres::RULES,
        );
    }
}

mod postgres_integration {
    mod check_ratchet_coverage;
    mod disable_directive_audit_postgres;
    mod extracted_dispatch;
    mod head_calls_only;
    mod parse_cache;
    mod postgres_hook;
    mod sql_demand;
    mod sql_integration;
    mod sql_scope;
    mod sql_scope_record_list;
}
