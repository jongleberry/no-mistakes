use super::events::{SqlSchemaEvent, SqlSchemaEventKind as Kind};
use super::model::SchemaProvenance;
use super::SchemaState;
use crate::migration_order::cmp_sql_rel;
use crate::types::SqlSchemaFileFacts;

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
mod possible_tables;
mod resolve;
mod scope;
mod steps;
pub(super) use alter::AttachmentCoverage;
use steps::Step;

pub(super) fn replay_files(files: &[(&str, &SqlSchemaFileFacts)]) -> SchemaState {
    let mut ordered: Vec<_> = files.to_vec();
    ordered.sort_by(|left, right| cmp_sql_rel(left.0, right.0));
    let mut state = steps::init_state(&ordered);
    let mut ctx = columns::ReplayContext::default();
    for (file, facts) in ordered {
        state.search_path = steps::default_search_path();
        replay_file(&mut state, &mut ctx, file, facts.ddl_facts());
        steps::discard_temporary(&mut state);
        ctx.uncertain_temp_names.clear();
    }
    alter::partition::finish_index_coverage(&mut state);
    state.routine_gap_index = Default::default();
    state
}

fn replay_file(
    state: &mut SchemaState,
    ctx: &mut columns::ReplayContext,
    file: &str,
    facts: &SqlSchemaFileFacts,
) {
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
    let mut tx = columns::TxState::default();
    let mut pending = scope::PendingForeignKeys::default();
    let mut previous = None;
    let mut active_do = None;
    let mut steps = steps.into_iter().peekable();
    while let Some(step) = steps.next() {
        let order = step.sort_key().0;
        if previous != Some(order) {
            pending.flush(state, file);
            previous = Some(order);
        }
        if columns::sync_do_scope(&mut active_do, order, state, ctx, &mut tx) {
            pending.flush(state, file);
        }
        let reversed = steps::inheritance_pair(state, &step, steps.peek());
        match step {
            Step::Event(event) => apply_event(state, ctx, &mut tx, &mut pending, file, event),
            Step::Unanalyzable(stmt) => {
                state.attachment_coverage = None;
                resolve::apply_unanalyzable(state, file, stmt);
            }
        }
        steps::restore_inheritance(state, reversed);
    }
    pending.flush(state, file);
    if active_do.is_some() {
        tx.end_implicit_do(state, ctx);
    }
}

fn apply_event<'a>(
    state: &mut SchemaState,
    ctx: &mut columns::ReplayContext,
    tx: &mut columns::TxState,
    pending: &mut scope::PendingForeignKeys<'a>,
    file: &str,
    event: &'a SqlSchemaEvent,
) {
    use super::events::SqlSchemaEventKind as Kind;
    // Explicit attachments update coverage in place. CREATE INDEX separately
    // invalidates it if the new index can change partition attachments.
    if !matches!(
        event.kind,
        Kind::AttachIndex(_)
            | Kind::CreateIndex(_)
            | Kind::CommentTable { .. }
            | Kind::CommentColumn { .. }
    ) {
        state.attachment_coverage = None;
    }
    let provenance = SchemaProvenance::new(file, event.line);
    if !ctx.uncertain_temp_names.is_empty() {
        steps::invalidate_uncertain_temp_shadow(state, ctx, &event.kind, &provenance);
    }
    if guards::skip_event(state, &event.kind, tx.unknown_path, &provenance) {
        return;
    }
    if tx.unknown_path && scope::depends_on_search_path(&event.kind) {
        state.attachment_coverage = None;
        if steps::drop_unqualified_temp(state, tx, &event.kind, &provenance) {
            return;
        }
        ctx.record_ambiguous_create(&event.kind);
        steps::invalidate_unknown_path_presence(state, &event.kind);
        if let Kind::Auxiliary(event) = &event.kind {
            auxiliary::invalidate_skipped_mutation(state, event, &provenance);
        }
        let reason = "statement target depends on an unknown search_path";
        let categories = steps::affected_categories(&event.kind);
        if let Some((target, only)) = scope::qualified_alter_target(&event.kind) {
            scope::mark_table_change(state, target, only, &categories, reason, &provenance);
        } else {
            resolve::poison_all_defined(state, &categories, reason, &provenance);
        }
        if let Kind::Auxiliary(event) = &event.kind {
            state.enum_label_only_gaps += usize::from(event.changes_only_enum_labels());
            auxiliary::record_opaque_routine(state, event, false);
        }
        return;
    }
    if (!state.possible_tables.is_empty() || !state.possibly_removed_tables.is_empty())
        && possible_tables::invalidate_shadowed_target(state, &event.kind, &provenance)
    {
        return;
    }
    let top_level = event.source_order.len() == 1;
    match &event.kind {
        Kind::CreateSchema {
            name,
            conditional: false,
        } => {
            if let Some(order) = state.last_routine_inventory_drop {
                // The earlier namespace may still have replayed definitions after DROP OWNED.
                state.clear_routines_in_schema(name);
                state.routine_schema_start.insert(name.clone(), order);
                state.routine_inventory_imports.remove(name);
            }
        }
        Kind::Auxiliary(aux) => auxiliary::apply(state, aux, &provenance, top_level),
        Kind::UnknownSearchPath { local } => tx.set_unknown_path(state, *local),
        Kind::OpaqueAlter { .. } => possible_tables::opaque_alter(state, &event.kind, &provenance),
        Kind::BeginTransaction => tx.begin(state, ctx),
        Kind::DiscardSession => {
            tx.set_search_path(state, &[], true, false, steps::default_search_path);
            steps::discard_temporary(state);
            ctx.uncertain_temp_names.clear();
        }
        Kind::DiscardTemp { conditional: false } => {
            steps::discard_temporary(state);
            ctx.uncertain_temp_names.clear();
        }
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
                pending.apply_or_defer(state, &event.kind, &provenance);
            }
        }
        Kind::AddColumn { .. } | Kind::AddConstraint { .. } => {
            pending.apply_or_defer(state, &event.kind, &provenance)
        }
        Kind::ValidateConstraint { table, name, only } => {
            pending.defer_validation(table, name, *only)
        }
        _ => dispatch::apply_object_event(state, &event.kind, ctx, &provenance),
    }
}

fn invalidate_unknown_path_presence(state: &mut SchemaState, kind: &Kind) {
    use super::events::SqlSchemaTableMutation;
    match kind {
        Kind::CreateTable(create) if !create.temporary => {
            if create.table.schema.is_none() {
                state.unmodeled_temp_names.insert(create.table.name.clone());
            }
            apply_table::invalidate_dropped_name(
                state,
                create.table.schema.as_deref(),
                &create.table.name,
            );
        }
        Kind::AlterTable {
            table,
            if_exists,
            mutation: SqlSchemaTableMutation::RenameTable { new },
            ..
        }
        | Kind::OpaqueAlter {
            table,
            if_exists,
            rename_target: Some(new),
            ..
        } if !(*if_exists
            && table.schema.is_some()
            && apply_table::is_proven_absent(state, table)) =>
        {
            apply_table::mark_unmodeled_temp_rename(state, table, None);
            apply_table::invalidate_dropped_name(state, table.schema.as_deref(), new);
        }
        Kind::Opaque { table_presence, .. } => {
            apply_table::invalidate_opaque_presence(state, table_presence, true);
        }
        _ => {}
    }
}
