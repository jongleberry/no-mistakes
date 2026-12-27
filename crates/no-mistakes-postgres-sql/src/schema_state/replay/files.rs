use super::{alter, operators, replay_file, resolve, steps, SchemaState, SqlSchemaFileFacts};
use crate::migration_order::sort_sql_files;

pub(in crate::schema_state) fn replay_files(
    files: &[(&str, &SqlSchemaFileFacts)],
    index_session: Option<bool>,
) -> SchemaState {
    let mut ordered: Vec<_> = files.to_vec();
    sort_sql_files(&mut ordered, |(path, _)| (*path).to_owned());
    let mut state = steps::init_state(&ordered);
    state.search_path_explicit = false;
    state.rebuild_namespace_index();
    let mut ctx = operators::replay_context(&ordered);
    let mut next_step = 0;
    for (file, facts) in ordered {
        if index_session != Some(true) {
            state.search_path = steps::default_search_path();
            state.search_path_explicit = false;
        }
        next_step = replay_file(
            &mut state,
            &mut ctx,
            file,
            facts.ddl_facts(),
            next_step,
            index_session.is_some(),
        );
        ctx.operators.record(facts.ddl_facts());
        steps::discard_temporary(&mut state);
        ctx.uncertain_temp_names.clear();
    }
    resolve::finish_comments(&mut state);
    alter::partition::finish_index_coverage(&mut state);
    state.routine_gap_index = Default::default();
    state.possible_view_renames.clear();
    state.fresh_type_schemas.clear();
    state.type_lookup_step = None;
    state
}
