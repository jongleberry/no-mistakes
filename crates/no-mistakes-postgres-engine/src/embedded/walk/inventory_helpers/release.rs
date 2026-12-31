//! Release scratch maps held by `InventoryHelpers` once their phase ends.
use super::InventoryHelpers;

impl InventoryHelpers {
    /// Drop walk-only tables before `InventoryHelpers` is published.
    pub(in crate::embedded::walk) fn release_walk_state(&mut self) {
        self.imports = Default::default();
        self.library_statements = Default::default();
        self.module_objects = Default::default();
        self.object_changes = Default::default();
        self.value_uses = Default::default();
        self.identity_stores = Default::default();
        self.left_slots = Default::default();
        self.opened_destructured_sql = Default::default();
        self.opened_destructured_cbs = Vec::new();
        self.opened_sql = Vec::new();
    }

    #[doc(hidden)]
    pub fn has_projection_state(&self, keep_queries: bool) -> bool {
        let sql_names = &self.sql_names;
        !self.guard_candidates.is_empty()
            || !self.top_level.is_empty()
            || !self.scoped.is_empty()
            || !self.library.is_empty()
            || !sql_names.summaries.is_empty()
            || !sql_names.imports.is_empty()
            || !sql_names.statics.is_empty()
            || !sql_names.exported_enums.is_empty()
            || !self.collections.is_empty()
            || !self.repeated.is_empty()
            || !self.deferred_member_calls.is_empty()
            || (!keep_queries && !self.queries.is_empty())
    }

    #[doc(hidden)]
    pub fn release_projection_state(&mut self, keep_queries: bool) {
        self.guard_candidates = Default::default();
        self.top_level = Default::default();
        self.scoped = Default::default();
        self.library = Default::default();
        self.sql_names = Default::default();
        self.collections = Default::default();
        self.repeated = Default::default();
        self.deferred_member_calls = Vec::new();
        if !keep_queries {
            self.queries = Default::default();
        }
    }
}
