use crate::postgres::embedded::WalkReuseSignals;
use crate::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use std::borrow::Cow;
use std::collections::BTreeSet;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct PreWalkKey {
    options: EmbeddedSqlOptions,
    types_empty: bool,
    legacy_defaults: bool,
    has_selected_names: bool,
    selects_executors: bool,
    has_query_name: bool,
    head_calls_only: bool,
}

impl PreWalkKey {
    pub(super) fn new(
        options: &EmbeddedSqlOptions,
        head_calls_only: bool,
        imported: &BTreeSet<Cow<'_, str>>,
        present: &super::names::ProfileNames<'_>,
        postgres_grouping: bool,
    ) -> Self {
        let mut key = options.clone();
        key.executor_type_names
            .retain(|name| imported.contains(name.as_str()));
        key.transaction_executor_type_names
            .retain(|name| imported.contains(name.as_str()));
        key.exact_constant_origins |= postgres_grouping;
        key.exclude_executor_names.clear();
        key.sql_literal_helpers.clear();
        if !key.track_explain_write_rollback {
            key.track_explain_factory_handles = false;
            key.track_explain_factory_disposal = false;
        }
        key.executor_names.retain(|name| present.contains(name));
        key.executor_factory_names
            .retain(|name| present.contains(name));
        Self {
            options: key,
            types_empty: options.executor_type_names.is_empty(),
            legacy_defaults: options.uses_legacy_executor_defaults(),
            has_selected_names: options.has_selected_executor_names(),
            selects_executors: options.selects_executors(),
            has_query_name: options.executor_names.iter().any(|name| name == "query"),
            head_calls_only,
        }
    }

    pub(super) fn base_family(&self) -> Self {
        let mut base = self.clone();
        base.options.track_explain_write_rollback = false;
        base.options.track_explain_factory_handles = false;
        base.options.track_explain_factory_disposal = false;
        base.options.track_transaction_helpers = false;
        base.options.preserve_sql_receiver_identity = false;
        base.options.follow_callable_transactions = false;
        base.options.track_share_lock_writes = false;
        base.options.track_redundant_prelocks = false;
        base
    }
}

pub(super) fn imported_names<'a>(program: &'a oxc_ast::ast::Program<'_>) -> BTreeSet<Cow<'a, str>> {
    use no_mistakes_core::ast::module_export_name;
    use oxc_ast::ast::{ImportDeclarationSpecifier, Statement};
    let mut names = BTreeSet::new();
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) => {
                for spec in import.specifiers.iter().flatten() {
                    if let ImportDeclarationSpecifier::ImportSpecifier(named) = spec {
                        names.insert(module_export_name(&named.imported));
                    }
                }
            }
            Statement::ExportFromDeclaration(export) => {
                for spec in &export.specifiers {
                    names.insert(module_export_name(&spec.local));
                }
            }
            _ => {}
        }
    }
    names
}

pub(super) fn is_tx_inert(
    facts: &EmbeddedSqlFileFacts,
    signals: &WalkReuseSignals,
    has_no_tx: bool,
) -> bool {
    has_no_tx
        && !signals.saw_using_decl.get()
        && !signals.saw_member_call_or_capture.get()
        && facts.calls.is_empty()
        && facts.pending_relative.calls.is_empty()
        && facts.object_queries.is_empty()
        && facts.imported_lock_helpers.is_empty()
        && facts.inventory_helper_invocations.is_empty()
        && facts.inventory_helpers.queries.is_empty()
        && facts.inventory_helpers.gap_paths.is_empty()
        && facts.inventory_helpers.unread_paths.is_empty()
        && facts.inventory_helpers.deferred_member_calls.is_empty()
        && !facts.inventory_helpers.has_guard_candidates()
        && facts.inventory_helpers.result_types.is_empty()
        && facts.inventory_helpers.covered_spans.is_empty()
        && facts.inventory_helpers.call_lines.is_empty()
        && facts.inventory_helpers.opened_sql.is_empty()
        && facts.transaction_callbacks == Default::default()
}

pub(super) fn can_project_named(
    facts: &EmbeddedSqlFileFacts,
    options: &EmbeddedSqlOptions,
) -> bool {
    !options.preserve_sql_receiver_identity
        && !options.track_lookup_key_bindings
        && options.executor_option_properties.is_empty()
        && facts
            .pending_relative
            .typed
            .named_calls
            .values()
            .all(|(_, call)| {
                // Imported helper holes refer to the walk's own site numbering.
                call.transaction_id.is_none()
                    && call.caller_transaction_id.is_none()
                    && !call.sql_text.as_deref().is_some_and(
                        no_mistakes_postgres_engine::embedded::helpers::sentinel::contains,
                    )
            })
}

pub(super) fn derive_non_tx(tx_facts: &EmbeddedSqlFileFacts) -> EmbeddedSqlFileFacts {
    let mut facts = tx_facts.clone();
    facts.inventory_helpers = Default::default();
    facts.lock_helper_summaries = Default::default();
    // With no transaction, option routing or lookup tracking, these are
    // the only extra fields transaction::annotate writes on a named import.
    // Keep its sequence, SQL and bindings pending until export resolution.
    for (_, call) in facts.pending_relative.typed.named_calls.values_mut() {
        call.lock_scope_analysis = false;
        call.track_share_lock_writes = false;
        call.track_redundant_prelocks = false;
        call.next_discarded_query = None;
        call.stable_prelock_parameters.clear();
        call.execution_awaited = false;
        call.execution_scope = 0;
        call.execution_range = (0, 0);
        call.result_type_range = None;
        call.execution_try = None;
    }
    facts
}

pub(super) fn has_object_queries(facts: &EmbeddedSqlFileFacts) -> bool {
    !facts.object_queries.is_empty()
        || facts
            .pending_relative
            .typed
            .named_text
            .values()
            .any(|text| text.has_object())
        || facts
            .pending_relative
            .export_trust
            .as_ref()
            .is_some_and(|trust| has_object_queries(&trust.facts))
}

pub(super) fn has_explain_calls(facts: &EmbeddedSqlFileFacts) -> bool {
    !facts.calls.is_empty()
        || !facts.pending_relative.calls.is_empty()
        || !facts.pending_relative.typed.named_calls.is_empty()
}

pub(super) fn store_rep(
    results: &mut [Option<EmbeddedSqlFileFacts>],
    indices: &[usize],
    facts: EmbeddedSqlFileFacts,
) {
    for &idx in &indices[1..] {
        results[idx] = Some(facts.clone());
    }
    results[indices[0]] = Some(facts);
}
