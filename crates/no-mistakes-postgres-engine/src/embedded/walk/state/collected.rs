use crate::embedded::{helpers, relative::PendingRelativeCall};
use crate::{EmbeddedSqlCall, EmbeddedSqlFragment, EmbeddedSqlVariant, UndeclaredExecutorType};
use std::collections::BTreeMap;

pub(crate) struct CollectedCalls {
    pub(crate) typed: crate::embedded::receiver_types::Pending,
    #[cfg(feature = "test-instrumentation")]
    pub(crate) lock_summary_passes: usize,
    pub(crate) lock_helper_summaries:
        crate::fx::FxHashMap<String, super::super::lock_helpers::Summary>,
    pub(crate) imported_lock_helpers: Vec<super::super::lock_helpers::Invocation>,
    pub(crate) transaction_callbacks: crate::embedded::scoped_bindings::TransactionCallbacks,
    pub(crate) undeclared_executor_types: Vec<UndeclaredExecutorType>,
    pub(crate) calls: Vec<EmbeddedSqlCall>,
    pub(crate) call_spans: Vec<(u32, u32)>,
    pub(crate) exported_helpers: crate::fx::FxHashMap<String, helpers::HelperSummary>,
    pub(crate) exported_programs:
        crate::fx::FxHashMap<String, std::sync::Arc<helpers::program::Program>>,
    pub(crate) exported_constants: crate::fx::FxHashMap<String, helpers::ExportedConstant>,
    pub(crate) exported_const_records: crate::fx::FxHashMap<String, helpers::ExportedConstRecord>,
    pub(crate) imported_record_escapes: Vec<helpers::ImportedRecordEscape>,
    pub(crate) pending_imported: Vec<helpers::PendingImportedSql>,
    pub(crate) pending_spans: BTreeMap<u32, (u32, u32)>,
    pub(crate) fragments: Vec<EmbeddedSqlFragment>,
    pub(crate) fragment_sites: Vec<Option<u32>>,
    pub(crate) fragment_variants: Vec<Vec<EmbeddedSqlVariant>>,
    pub(crate) call_fragments:
        crate::fx::FxHashMap<(u32, u32), Vec<crate::embedded::CallSqlFragment>>,
    pub(crate) runtime_loop_appends: Vec<crate::embedded::CallSqlFragment>,
    pub(crate) param_append_fragments: Vec<crate::embedded::CallSqlFragment>,
    pub(crate) pending_calls: Vec<PendingRelativeCall>,
    pub(crate) diagnostic_member_queries:
        std::collections::BTreeMap<u32, crate::embedded::UnprovenMemberQuery>,
    pub(crate) confirmed_order: Vec<u32>,
    /// Confirmed forwarded applications: outer call span to SQL argument index.
    pub(crate) forwarded_sql_slots: crate::fx::FxHashMap<(u32, u32), usize>,
    pub(crate) unproven_member_queries: Vec<crate::embedded::UnprovenMemberQuery>,
}

pub(super) fn vitest_imports(
    program: &oxc_ast::ast::Program<'_>,
    head_calls_only: bool,
) -> crate::fx::FxHashSet<String> {
    if head_calls_only {
        Default::default()
    } else {
        super::super::finite_identifiers::vitest_it_imports(program)
    }
}

pub(super) fn collect_functions<'a>(
    program: &oxc_ast::ast::Program<'a>,
    source: &'a str,
    options: &crate::embedded::EmbeddedSqlOptions,
    head_calls_only: bool,
) -> super::super::resolve::LocalFunctions {
    if head_calls_only {
        super::super::resolve::LocalFunctions::collect_heads_with_raw(
            program,
            &options.trusted_sql_tags,
            &options.raw_sql_tags,
        )
    } else {
        super::super::resolve::LocalFunctions::collect_with_raw(
            program,
            source,
            &options.trusted_sql_tags,
            &options.raw_sql_tags,
        )
    }
}

// Project only helpers returning a factory imported from this profile.
// The importing file resolves its barrel against these prepared facts.
pub(super) fn with_wrappers(
    mut pending: crate::embedded::receiver_types::Pending,
    functions: &super::super::resolve::LocalFunctions,
    scoped: &crate::embedded::scoped_bindings::ScopedExecutors,
) -> crate::embedded::receiver_types::Pending {
    pending.factory_wrappers = functions
        .returned_factories
        .iter()
        .filter(|(_, factory)| scoped.factories.contains(*factory))
        .map(|(name, _)| name.clone())
        .collect();
    pending
}
