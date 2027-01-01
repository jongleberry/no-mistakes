//! Release collect- and projection-only fields from `EmbeddedSqlFileFacts`.
use super::EmbeddedSqlFileFacts;
use crate::embedded::receiver_types::Module;
use std::sync::Arc;

impl EmbeddedSqlFileFacts {
    /// Drop fields consumed before `PostgresFileFacts` shares profile records.
    #[doc(hidden)]
    pub fn release_collect_state(&mut self) {
        self.postgres_rule_ids = Vec::new();
        self.forwarded_sql_slots = Default::default();
    }

    /// Whether any projection-only field still holds state that can be freed.
    #[doc(hidden)]
    pub fn has_projection_state(&self, keep_inventory_queries: bool) -> bool {
        self.record_unproven_spans
            || self.pending_relative != Default::default()
            || self
                .inventory_helpers
                .has_projection_state(keep_inventory_queries)
            || !self.lock_helper_summaries.is_empty()
            || !self.imported_lock_helpers.is_empty()
            || !self.inventory_helper_invocations.is_empty()
            || !self.exported_helpers.is_empty()
            || !self.exported_programs.is_empty()
            || !self.silent_functions.is_empty()
            || !self.function_return_fragments.is_empty()
            || !self.exported_constants.is_empty()
            || !self.exported_const_records.is_empty()
            || !self.imported_record_escapes.is_empty()
            || !self.static_fragments.is_empty()
            || !self.pending_imported.is_empty()
            || self
                .calls
                .iter()
                .any(|call| call.deferred_template.is_some())
    }

    /// Drop projection-only tables after relative/helper projection completes.
    #[doc(hidden)]
    pub fn release_projection_state(
        &mut self,
        keep_inventory_queries: bool,
        vacant_module: &Arc<Module>,
    ) {
        self.inventory_helpers
            .release_projection_state(keep_inventory_queries);
        self.inventory_helper_invocations = Vec::new();
        self.lock_helper_summaries = Default::default();
        self.imported_lock_helpers = Vec::new();
        self.exported_helpers = Default::default();
        self.exported_programs = Default::default();
        self.silent_functions = Default::default();
        self.function_return_fragments = Default::default();
        self.exported_constants = Default::default();
        self.exported_const_records = Default::default();
        self.imported_record_escapes = Vec::new();
        self.static_fragments = Default::default();
        self.pending_imported = Vec::new();
        self.pending_relative = Default::default();
        self.pending_relative.typed.module = Arc::clone(vacant_module);
        self.record_unproven_spans = false;
        for call in &mut self.calls {
            call.deferred_template = None;
        }
    }
}
