use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::TransactionFileFacts;
use no_mistakes_rules_queues::queue_rate_limit_error_delay::host::RateLimitFileFacts;

pub(super) fn transaction_file_facts(facts: &TsFileFacts) -> TransactionFileFacts<'_> {
    TransactionFileFacts {
        value_flow: &facts.value_flow,
        imported_bindings: &facts.imported_bindings,
        exported_bindings: &facts.exported_bindings,
        star_reexport_specifiers: &facts.star_reexport_specifiers,
        callable_bindings: &facts.callable_bindings,
        callable_binding_declared_at: &facts.callable_binding_declared_at,
        callable_scope_ids: &facts.callable_scope_ids,
        exported_functions: &facts.exported_functions,
        class_scopes: &facts.class_scopes,
        builtin_receiver_calls: &facts.builtin_receiver_calls,
        builtin_callback_calls: &facts.builtin_callback_calls,
        symbol_references: facts.symbol_references(),
    }
}

pub(super) fn rate_limit_file_facts(facts: &TsFileFacts) -> RateLimitFileFacts<'_> {
    RateLimitFileFacts {
        parse_error: facts.parse_error.as_deref(),
        operational_error: facts.operational_error.as_deref(),
        fatal_parse_error: facts.fatal_parse_error,
        imported_bindings: &facts.imported_bindings,
        module_bindings: facts.module_bindings.as_deref(),
    }
}
