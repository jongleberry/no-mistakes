use super::{SchemaProvenance, SchemaState, SqlSchemaEvent, SqlSchemaEventKind as Kind};
use crate::migration_order::sort_sql_files;
use crate::types::SqlSchemaFileFacts;
use steps::{invalidate_uncertain_temp_shadow, Step};
mod alter;
mod apply_constraints;
mod apply_table;
mod auxiliary;
mod columns;
mod dependencies;
mod dispatch;
mod foreign_servers;
mod guards;
mod indexes_sequences;
mod names;
mod operators;
mod possible_tables;
mod resolve;
mod scope;
#[cfg(test)]
mod scope_tests;
mod steps;
mod type_inventory;
pub(super) use alter::AttachmentCoverage;
pub(super) fn replay_files(files: &[(&str, &SqlSchemaFileFacts)]) -> SchemaState {
    let mut ordered: Vec<_> = files.to_vec();
    sort_sql_files(&mut ordered, |(path, _)| (*path).to_owned());
    let mut state = steps::init_state(&ordered);
    state.search_path_explicit = false;
    state.rebuild_namespace_index();
    let mut ctx = operators::replay_context(&ordered);
    let mut next_step = 0;
    for (file, facts) in ordered {
        state.search_path = steps::default_search_path();
        state.search_path_explicit = false;
        next_step = replay_file(&mut state, &mut ctx, file, facts.ddl_facts(), next_step);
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
fn replay_file(
    state: &mut SchemaState,
    ctx: &mut columns::ReplayContext,
    file: &str,
    facts: &SqlSchemaFileFacts,
    first_step: usize,
) -> usize {
    let mut steps: Vec<Step<'_>> =
        Vec::with_capacity(facts.schema_events.len() + facts.unanalyzable_statements.len());
    steps.extend(facts.schema_events.iter().map(Step::Event));
    steps.extend(
        facts
            .unanalyzable_statements
            .iter()
            .filter(|stmt| stmt.schema_unanalyzable && !stmt.rolled_back_for_replay)
            .map(Step::Unanalyzable),
    );
    steps.sort_by(|left, right| left.sort_key().cmp(&right.sort_key()));
    let mut tx = columns::TxState::for_file(&facts.schema_events);
    let mut pending = scope::PendingAlterTable::default();
    let mut previous = None;
    let mut active_do = None;
    let next_step = first_step + steps.len();
    for (ordinal, step) in steps.iter().enumerate() {
        let order = step.sort_key().0;
        if previous != Some(order) {
            pending.flush(state);
            type_inventory::prepare_defaults(state, &steps[ordinal..]);
            previous = Some(order);
            state.type_lookup_step = Some(first_step + ordinal);
        }
        if columns::sync_do_scope(&mut active_do, order, state, ctx, &mut tx) {
            pending.flush(state);
        }
        let reversed = steps::inheritance_pair(state, step, steps.get(ordinal + 1));
        let mut provenance = SchemaProvenance::new(file, step.sort_key().1);
        provenance.replay_step = Some(first_step + ordinal);
        ctx.operators
            .bind(&mut provenance, state, facts, order, tx.unknown_path);
        match step {
            Step::Event(event) => apply_event(state, ctx, &mut tx, &mut pending, provenance, event),
            Step::Unanalyzable(stmt) => {
                state.attachment_coverage = None;
                resolve::apply_unanalyzable(state, &provenance, stmt, tx.unknown_path);
            }
        }
        steps::restore_inheritance(state, reversed);
    }
    pending.flush(state);
    if active_do.is_some() {
        tx.end_implicit_do(state, ctx);
    }
    next_step
}
fn apply_event<'a>(
    state: &mut SchemaState,
    ctx: &mut columns::ReplayContext,
    tx: &mut columns::TxState,
    pending: &mut scope::PendingAlterTable<'a>,
    mut provenance: SchemaProvenance,
    event: &'a SqlSchemaEvent,
) {
    steps::invalidate_attachment_coverage(state, &event.kind);
    provenance.preserves_namespace = matches!(
        event.kind,
        Kind::OpaqueAlter {
            preserves_namespace: true,
            ..
        }
    );
    if !ctx.uncertain_temp_names.is_empty() {
        invalidate_uncertain_temp_shadow(state, ctx, &event.kind, tx.is_active(), &provenance);
    }
    if guards::skip_event(state, &event.kind, tx.unknown_path, &provenance) {
        return;
    }
    scope::invalidate_displaced_comments(state, &event.kind, tx.unknown_path, &provenance);
    if tx.unknown_path && scope::depends_on_search_path(&event.kind) {
        state.attachment_coverage = None;
        if steps::drop_unqualified_temp(state, tx, &event.kind, &provenance) {
            return;
        }
        ctx.record_ambiguous_create(&event.kind);
        scope::invalidate_unknown_path_presence(state, &event.kind);
        if let Kind::Auxiliary(event) = &event.kind {
            auxiliary::invalidate_skipped_mutation(state, event, &provenance);
        }
        let reason = "statement target depends on an unknown search_path";
        let categories = steps::affected_categories(&event.kind);
        if let Some((target, only)) = scope::qualified_alter_target(&event.kind) {
            scope::mark_table_change(state, target, only, &categories, reason, &provenance);
        } else {
            resolve::unknown_path_gap(state, &event.kind, &categories, reason, &provenance);
        }
        if let Kind::Auxiliary(event) = &event.kind {
            auxiliary::record_enum_gap(state, event);
            auxiliary::record_opaque_routine(state, event, false);
        }
        return;
    }
    if scope::scope_conditional_attachment(state, &event.kind, &provenance) {
        return;
    }
    if (!state.possible_tables.is_empty() || !state.possibly_removed_tables.is_empty())
        && possible_tables::invalidate_shadowed_target(state, &event.kind, &provenance)
    {
        return;
    }
    type_inventory::record_type_creation(state, &event.kind);
    let top_level = event.source_order.len() == 1;
    match &event.kind {
        Kind::CreateSchema {
            name,
            conditional: false,
        } => state.record_created_schema(name, provenance.replay_step),
        Kind::OpaqueTypeInventory => state.fresh_type_schemas.clear(),
        Kind::Auxiliary(aux) => {
            auxiliary::apply(state, aux, &provenance, top_level, !tx.unknown_path);
        }
        Kind::UnknownSearchPath { local } => tx.set_unknown_path(state, *local),
        Kind::OpaqueAlter { .. } => possible_tables::opaque_alter(state, &event.kind, &provenance),
        Kind::BeginTransaction => tx.begin(state, ctx),
        Kind::DiscardSession => {
            tx.set_search_path(state, &[], true, false, steps::default_search_path);
            steps::discard_temp_in_tx(state, ctx, tx);
        }
        Kind::DiscardTemp { conditional: false } => steps::discard_temp_in_tx(state, ctx, tx),
        Kind::DiscardTemp { conditional: true } => {
            steps::invalidate_temporary(state, ctx, &provenance);
        }
        Kind::CommitTransaction { chain } => tx.commit(state, ctx, *chain),
        Kind::RollbackTransaction { chain } => tx.rollback(state, ctx, *chain),
        Kind::SearchPath {
            schemas,
            default,
            local,
        } => tx.set_search_path(state, schemas, *default, *local, steps::default_search_path),
        Kind::CreateTable(create) => apply_table::create_table(state, ctx, tx, create, &provenance),
        Kind::AddConstraint { guard: Some(_), .. } => {
            if guards::constraint_missing(state, &event.kind, &provenance) {
                pending.apply_or_defer(state, &event.kind, &provenance, tx.unknown_path);
            }
        }
        Kind::AddColumn { .. } | Kind::AddConstraint { .. } => {
            pending.apply_or_defer(state, &event.kind, &provenance, tx.unknown_path);
        }
        Kind::ValidateConstraint { table, name, only } => {
            pending.defer_validation(table, name, *only);
        }
        _ => dispatch::apply_object_event(state, event, ctx, tx, &provenance),
    }
}
