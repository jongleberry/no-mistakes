use super::ReplayContext;
use crate::schema_state::model::SchemaProvenance;
use crate::schema_state::SchemaState;
use std::collections::BTreeMap;

struct SavedSearchPath {
    schemas: Vec<String>,
    explicit: bool,
    unknown: bool,
}

#[derive(Default)]
pub(in crate::schema_state::replay) struct TxState {
    active: bool,
    implicit_do: bool,
    saved_search_path: Option<SavedSearchPath>,
    rollback_snapshot: Option<(SchemaState, ReplayContext, bool)>,
    pub(in crate::schema_state::replay) unknown_path: bool,
    commit_drop_tables: BTreeMap<(String, String), (bool, SchemaProvenance)>,
}

impl TxState {
    pub(in crate::schema_state::replay) fn is_active(&self) -> bool {
        self.active
    }

    pub(in crate::schema_state::replay) fn record_commit_drop(
        &mut self,
        key: (String, String),
        provenance: SchemaProvenance,
        possible: bool,
    ) {
        if possible {
            self.commit_drop_tables
                .entry(key)
                .or_insert((true, provenance));
        } else {
            self.commit_drop_tables.insert(key, (false, provenance));
        }
    }

    pub(in crate::schema_state::replay) fn clear_commit_drop(&mut self, key: &(String, String)) {
        self.commit_drop_tables.remove(key);
    }

    pub(in crate::schema_state::replay) fn retain_live_commit_drops(
        &mut self,
        state: &SchemaState,
    ) {
        self.commit_drop_tables
            .retain(|key, _| state.relations.contains_key(key));
    }

    pub(in crate::schema_state::replay) fn relocate_commit_drop(
        &mut self,
        old: &(String, String),
        new: (String, String),
    ) {
        self.commit_drop_tables.remove(&new);
        if let Some(entry) = self.commit_drop_tables.remove(old) {
            self.commit_drop_tables.insert(new, entry);
        }
    }

    pub(in crate::schema_state::replay) fn begin(
        &mut self,
        state: &SchemaState,
        ctx: &ReplayContext,
    ) {
        if !self.active {
            self.rollback_snapshot = Some((state.clone(), ctx.clone(), self.unknown_path));
        }
        self.active = true;
        self.implicit_do = false;
    }

    pub(in crate::schema_state::replay) fn begin_implicit_do(
        &mut self,
        state: &SchemaState,
        ctx: &ReplayContext,
    ) {
        if !self.active {
            self.rollback_snapshot = Some((state.clone(), ctx.clone(), self.unknown_path));
            self.active = true;
            self.implicit_do = true;
        }
    }

    pub(in crate::schema_state::replay) fn end_implicit_do(
        &mut self,
        state: &mut SchemaState,
        ctx: &mut ReplayContext,
    ) {
        if self.implicit_do {
            self.commit(state, ctx, false);
        }
    }

    pub(in crate::schema_state::replay) fn commit(
        &mut self,
        state: &mut SchemaState,
        ctx: &mut ReplayContext,
        chain: bool,
    ) {
        self.restore_local_path(state);
        state.unmodeled_temp_names.retain(|_, expires| !*expires);
        for (key, (possible, provenance)) in std::mem::take(&mut self.commit_drop_tables) {
            if state.relations.contains_key(&key) {
                super::super::apply_table::apply_commit_drop(
                    state,
                    ctx,
                    key,
                    possible,
                    &provenance,
                );
            }
        }
        self.active = chain;
        self.implicit_do = false;
        self.rollback_snapshot = chain.then(|| (state.clone(), ctx.clone(), self.unknown_path));
    }

    pub(in crate::schema_state::replay) fn rollback(
        &mut self,
        state: &mut SchemaState,
        ctx: &mut ReplayContext,
        chain: bool,
    ) {
        let was_implicit = self.implicit_do;
        if let Some((saved_state, saved_ctx, saved_unknown)) = self.rollback_snapshot.take() {
            *state = saved_state;
            *ctx = saved_ctx;
            self.unknown_path = saved_unknown;
        } else {
            self.restore_local_path(state);
        }
        self.saved_search_path = None;
        self.commit_drop_tables.clear();
        let chained = chain || was_implicit;
        self.active = chained;
        self.implicit_do = was_implicit && !chain;
        self.rollback_snapshot = chained.then(|| (state.clone(), ctx.clone(), self.unknown_path));
    }

    pub(in crate::schema_state::replay) fn set_unknown_path(
        &mut self,
        state: &SchemaState,
        local: Option<bool>,
    ) {
        if self.prepare_assignment(state, local == Some(true)) {
            self.unknown_path = true;
        }
    }

    pub(in crate::schema_state::replay) fn set_search_path(
        &mut self,
        state: &mut SchemaState,
        schemas: &[String],
        default: bool,
        local: bool,
        default_path: fn() -> Vec<String>,
    ) {
        if !self.prepare_assignment(state, local) {
            return;
        }
        self.unknown_path = false;
        state.search_path_explicit = !default;
        state.search_path = if default {
            default_path()
        } else {
            schemas.to_vec()
        };
    }

    fn restore_local_path(&mut self, state: &mut SchemaState) {
        if let Some(saved) = self.saved_search_path.take() {
            state.search_path = saved.schemas;
            state.search_path_explicit = saved.explicit;
            self.unknown_path = saved.unknown;
        }
    }

    fn prepare_assignment(&mut self, state: &SchemaState, local: bool) -> bool {
        if local {
            if !self.active {
                return false;
            }
            self.saved_search_path
                .get_or_insert_with(|| SavedSearchPath {
                    schemas: state.search_path.clone(),
                    explicit: state.search_path_explicit,
                    unknown: self.unknown_path,
                });
        } else {
            self.saved_search_path = None;
        }
        true
    }
}
