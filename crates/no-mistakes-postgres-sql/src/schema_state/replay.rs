use super::events::SqlSchemaEvent;
use super::model::SchemaProvenance;
use super::SchemaState;
use crate::migration_order::cmp_sql_rel;
use crate::types::SqlSchemaFileFacts;

mod apply_constraints;
mod apply_table;
mod columns;
mod dependencies;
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
        steps::discard_temporary(&mut state, &mut ctx);
    }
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
            pending.flush(state, &ctx.views, file);
            previous = Some(order);
        }
        if columns::sync_do_scope(&mut active_do, order, state, &mut tx) {
            pending.flush(state, &ctx.views, file);
        }
        match step {
            Step::Event(event) => apply_event(state, ctx, &mut tx, &mut pending, file, event),
            Step::Unanalyzable(stmt) => resolve::apply_unanalyzable(state, file, stmt),
        }
    }
    pending.flush(state, &ctx.views, file);
    if active_do.is_some() {
        tx.end_implicit_do(state);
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
        resolve::apply_opaque(
            state,
            scope::qualified_alter_target(&event.kind),
            &steps::affected_categories(&event.kind),
            "statement target depends on an unknown search_path",
            &provenance,
        );
        return;
    }
    match &event.kind {
        Kind::UnknownSearchPath { local } => tx.set_unknown_path(state, *local),
        Kind::OpaqueAlter { .. } => scope::opaque_alter(state, &event.kind, &provenance),
        Kind::BeginTransaction => tx.begin(),
        Kind::DiscardSession => {
            tx.set_search_path(state, &[], true, false, steps::default_search_path);
            steps::discard_temporary(state, ctx);
        }
        Kind::CommitTransaction { chain } => tx.commit(state, *chain),
        Kind::SearchPath {
            schemas,
            default,
            local,
        } => tx.set_search_path(state, schemas, *default, *local, steps::default_search_path),
        Kind::CreateTable(create) => apply_table::create_table(state, ctx, tx, create, &provenance),
        Kind::AddColumn { .. } | Kind::AddConstraint { .. } => {
            pending.apply_or_defer(state, &ctx.views, &event.kind, &provenance)
        }
        Kind::ValidateConstraint { table, name } => {
            if let Some(rel) = resolve::existing_mut(state, table) {
                if let Some(fk) = rel.foreign_keys.get_mut(name) {
                    fk.validated = true;
                }
                if let Some(check) = rel.check_constraints.get_mut(name) {
                    check.validated = true;
                }
            }
        }
        Kind::SetColumnDefault {
            table,
            column,
            default_expression,
        } => {
            if let Some(col) = resolve::column_mut(state, table, column) {
                col.default_expression = default_expression.clone();
            }
        }
        Kind::SetColumnNotNull {
            table,
            column,
            not_null,
        } => {
            if let Some(col) = resolve::column_mut(state, table, column) {
                col.nullable = !*not_null;
            }
        }
        Kind::AddColumnIdentity {
            table,
            column,
            identity,
        } => {
            if let Some(col) = resolve::column_mut(state, table, column) {
                col.identity = Some(*identity);
                col.nullable = false;
            }
        }
        Kind::DropTable {
            table,
            if_exists,
            cascade,
        } => {
            if *cascade && !ctx.views.is_empty() {
                ctx.views_may_have_cascaded = true;
            }
            apply_table::drop_table(state, table, *if_exists, *cascade, &provenance);
        }
        Kind::CreateView { .. } | Kind::DropView { .. } | Kind::AlterView { .. } => {
            ctx.apply_view_event(state, &event.kind)
        }
        Kind::CreateIndex(i) => indexes_sequences::create_index(state, ctx, i, &provenance),
        Kind::DropIndex {
            name,
            if_exists,
            cascade,
        } => indexes_sequences::drop_index(state, name, *if_exists, *cascade, &provenance),
        Kind::CreateSequence {
            name,
            if_not_exists,
            temporary,
            owned_by,
        } => indexes_sequences::create_sequence(
            state,
            &ctx.views,
            name,
            *if_not_exists,
            *temporary,
            owned_by.as_ref().map(|opt| opt.as_deref()),
            &provenance,
        ),
        Kind::AlterSequenceOwner { .. } | Kind::DropSequence { .. } => {
            indexes_sequences::ownership::apply(state, &event.kind, &provenance)
        }
        Kind::CommentTable { .. } | Kind::CommentColumn { .. } => {
            scope::apply_comment(state, &event.kind, provenance);
        }
        Kind::Opaque {
            target,
            categories,
            reason,
        } => resolve::apply_opaque(state, target.as_ref(), categories, reason, &provenance),
        Kind::OpaqueIndex { name, reason } => {
            indexes_sequences::opaque_index(state, name, reason, &provenance)
        }
    }
}
