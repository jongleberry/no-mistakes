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
        source: &str,
        no_escapes: bool,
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
        if no_escapes {
            key.executor_names
                .retain(|name| contains_exact_token(source, name));
            key.executor_factory_names
                .retain(|name| contains_exact_token(source, name));
        }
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

fn contains_exact_token(source: &str, needle: &str) -> bool {
    let Some(first) = needle.chars().next() else {
        return false;
    };
    let step = first.len_utf8();
    let bytes = source.as_bytes();
    let mut offset = 0;
    while let Some(rel) = source[offset..].find(needle) {
        let start = offset + rel;
        let end = start + needle.len();
        let left_ok = start == 0 || !is_ascii_ident_byte(bytes[start - 1]);
        let right_ok = end == bytes.len() || !is_ascii_ident_byte(bytes[end]);
        if left_ok && right_ok {
            return true;
        }
        offset = start + step;
    }
    false
}

fn is_ascii_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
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
        && !signals.used_tx_appended_identifier.get()
        && !signals.saw_member_call_or_capture.get()
        && facts.calls.is_empty()
        && facts.pending_relative.calls.is_empty()
        && facts.pending_relative.typed.named_calls.is_empty()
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

pub(super) fn derive_non_tx(tx_facts: &EmbeddedSqlFileFacts) -> EmbeddedSqlFileFacts {
    let mut facts = tx_facts.clone();
    facts.inventory_helpers = Default::default();
    facts.lock_helper_summaries = Default::default();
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
