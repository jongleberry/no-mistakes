use super::{
    alter, columns::TxState, operators, replay_file, resolve, steps, SchemaState,
    SqlSchemaFileFacts,
};
use crate::migration_order::sort_sql_files;

pub(in crate::schema_state) struct IndexSession {
    pub(in crate::schema_state) shared: bool,
    pub(in crate::schema_state) wrap_each_file: bool,
}

pub(in crate::schema_state) fn replay_files(
    files: &[(&str, &SqlSchemaFileFacts)],
    index_session: Option<IndexSession>,
) -> SchemaState {
    let mut ordered: Vec<_> = files.to_vec();
    sort_sql_files(&mut ordered, |(path, _)| (*path).to_owned());
    let mut state = steps::init_state(&ordered);
    state.search_path_explicit = false;
    state.rebuild_namespace_index();
    let mut ctx = operators::replay_context(&ordered);
    let mut next_step = 0;
    let shared = index_session.as_ref().is_some_and(|runner| runner.shared);
    let wrap = index_session
        .as_ref()
        .is_some_and(|runner| runner.wrap_each_file);
    let shared_rollback = shared
        && !wrap
        && ordered.iter().any(|(_, facts)| {
            facts
                .ddl_facts()
                .schema_events
                .iter()
                .any(|event| matches!(event.kind, super::Kind::RollbackTransaction { .. }))
        });
    let mut index_tx = index_session.map(|_| TxState::default());
    for (file, facts) in ordered {
        let facts = facts.ddl_facts();
        if !shared {
            state.search_path = steps::default_search_path();
            state.search_path_explicit = false;
        }
        if let Some(tx) = &mut index_tx {
            tx.prepare_index_file(&facts.schema_events, shared_rollback, !shared);
            if wrap {
                tx.begin(&state, &ctx);
            }
        }
        next_step = replay_file(
            &mut state,
            &mut ctx,
            file,
            facts,
            next_step,
            index_tx.as_mut(),
        );
        ctx.operators.record(facts);
        if let Some(tx) = &mut index_tx {
            if wrap && tx.is_active() {
                tx.commit(&mut state, &mut ctx, false);
            }
            if !shared {
                if tx.is_active() {
                    tx.rollback(&mut state, &mut ctx, false);
                }
                *tx = TxState::default();
            }
        }
        if !shared {
            steps::discard_temporary(&mut state);
            ctx.uncertain_temp_names.clear();
        }
    }
    resolve::finish_comments(&mut state);
    alter::partition::finish_index_coverage(&mut state);
    state.routine_gap_index = Default::default();
    state.possible_view_renames.clear();
    state.fresh_type_schemas.clear();
    state.type_lookup_step = None;
    state
}
