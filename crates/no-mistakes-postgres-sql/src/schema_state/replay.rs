use super::events::SqlSchemaEvent;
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
mod indexes_sequences;
mod names;
mod resolve;
mod scope;
mod steps;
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
        ctx.discard_temporary();
    }
    alter::partition::finish_index_coverage(&mut state);
    #[cfg(debug_assertions)]
    debug_assert!(state.index_owners.matches(&state.relations));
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
            .filter(|stmt| stmt.schema_unanalyzable)
            .map(Step::Unanalyzable),
    );
    steps.sort_by(|left, right| left.sort_key().cmp(&right.sort_key()));
    let mut tx = columns::TxState::default();
    let mut pending = scope::PendingForeignKeys::default();
    let mut previous = None;
    let mut active_do = None;
    for step in steps {
        let order = step.sort_key().0;
        if previous != Some(order) {
            pending.flush(state, file);
            previous = Some(order);
        }
        if columns::sync_do_scope(&mut active_do, order, state, ctx, &mut tx) {
            pending.flush(state, file);
        }
        match step {
            Step::Event(event) => apply_event(state, ctx, &mut tx, &mut pending, file, event),
            Step::Unanalyzable(stmt) => {
                resolve::apply_unanalyzable(state, file, stmt);
                if resolve::unanalyzable_creates_temp_only(stmt) {
                    ctx.note_opaque_temp_create();
                } else if resolve::unanalyzable_may_create_relation(stmt) {
                    ctx.note_opaque_create();
                }
            }
        }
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
    let provenance = SchemaProvenance::new(file, event.line);
    if tx.unknown_path && scope::depends_on_search_path(&event.kind) {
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
        if let Some(target) = scope::qualified_alter_target(&event.kind) {
            resolve::apply_opaque(state, Some(target), &categories, reason, &provenance);
        } else {
            resolve::poison_all_defined(state, &categories, reason, &provenance);
        }
        return;
    }
    match &event.kind {
        Kind::Auxiliary(event) => {
            ctx.note_conditional_auxiliary(state, event);
            auxiliary::apply(state, event, &provenance);
        }
        Kind::UnknownSearchPath { local } => tx.set_unknown_path(state, *local),
        Kind::OpaqueAlter { .. } => scope::opaque_alter(state, ctx, &event.kind, &provenance),
        Kind::BeginTransaction => tx.begin(state, ctx),
        Kind::DiscardSession => {
            tx.set_search_path(state, &[], true, false, steps::default_search_path);
            steps::discard_temporary(state);
            ctx.discard_temporary();
        }
        Kind::CommitTransaction { chain } => tx.commit(state, ctx, *chain),
        Kind::RollbackTransaction { chain } => tx.rollback(state, ctx, *chain),
        Kind::SearchPath {
            schemas,
            default,
            local,
        } => tx.set_search_path(state, schemas, *default, *local, steps::default_search_path),
        Kind::CreateTable(create) => apply_table::create_table(state, ctx, tx, create, &provenance),
        Kind::AddColumn { .. } | Kind::AddConstraint { .. } => {
            pending.apply_or_defer(state, &event.kind, &provenance)
        }
        Kind::ValidateConstraint { table, name, only } => {
            pending.defer_validation(table, name, *only)
        }
        Kind::DropTable {
            table,
            if_exists,
            cascade,
        } => {
            let dropped = apply_table::drop_table(state, table, *if_exists, *cascade, &provenance);
            if table.schema.is_some() {
                for key in dropped {
                    ctx.note_table_absent(key);
                }
            }
        }
        Kind::Opaque { table_presence, .. } => {
            match table_presence {
                super::events::OpaqueTablePresence::None => {}
                super::events::OpaqueTablePresence::TempTable(_) => ctx.note_opaque_temp_create(),
                _ => ctx.note_opaque_create(),
            }
            dispatch::apply_object_event(state, &event.kind, &provenance);
        }
        _ => dispatch::apply_object_event(state, &event.kind, &provenance),
    }
}
