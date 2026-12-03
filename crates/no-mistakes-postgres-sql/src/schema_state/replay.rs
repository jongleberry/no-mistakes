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
mod indexes_sequences;
mod names;
mod resolve;
mod scope;
mod steps;
use steps::Step;

pub(super) fn replay_files(files: &[(&str, &SqlSchemaFileFacts)]) -> SchemaState {
    let mut ordered: Vec<_> = files.to_vec();
    ordered.sort_by(|left, right| cmp_sql_rel(left.0, right.0));
    let mut state = SchemaState {
        migration_order: ordered
            .iter()
            .map(|(path, _)| (*path).to_string())
            .collect(),
        search_path: default_search_path(),
        ..SchemaState::default()
    };
    for (file, facts) in ordered {
        state.search_path = default_search_path();
        replay_file(&mut state, file, facts.ddl_facts());
        steps::discard_temporary(&mut state);
    }
    alter::partition::finish_index_coverage(&mut state);
    state
}

fn default_search_path() -> Vec<String> {
    vec!["public".to_string()]
}

fn replay_file(state: &mut SchemaState, file: &str, facts: &SqlSchemaFileFacts) {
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
    for step in steps {
        let order = step.sort_key().0;
        if previous != Some(order) {
            pending.flush(state, file);
            previous = Some(order);
        }
        match step {
            Step::Event(event) => apply_event(state, &mut tx, &mut pending, file, event),
            Step::Unanalyzable(stmt) => resolve::apply_unanalyzable(state, file, stmt),
        }
    }
    pending.flush(state, file);
}

fn apply_event<'a>(
    state: &mut SchemaState,
    tx: &mut columns::TxState,
    pending: &mut scope::PendingForeignKeys<'a>,
    file: &str,
    event: &'a SqlSchemaEvent,
) {
    use super::events::SqlSchemaEventKind as Kind;
    let provenance = SchemaProvenance::new(file, event.line);
    if tx.unknown_path && scope::depends_on_search_path(&event.kind) {
        resolve::poison_all_defined(
            state,
            &steps::affected_categories(&event.kind),
            "statement target depends on an unknown search_path",
            &provenance,
        );
        return;
    }
    match &event.kind {
        Kind::Auxiliary(event) => auxiliary::apply(state, event, &provenance),
        Kind::UnknownSearchPath { local } => tx.set_unknown_path(state, *local),
        Kind::OpaqueAlter { .. } => scope::opaque_alter(state, &event.kind, &provenance),
        Kind::BeginTransaction => tx.begin(),
        Kind::DiscardSession => {
            tx.set_search_path(state, &[], true, false, default_search_path);
            steps::discard_temporary(state);
        }
        Kind::CommitTransaction { chain } => tx.commit(state, *chain),
        Kind::SearchPath {
            schemas,
            default,
            local,
        } => tx.set_search_path(state, schemas, *default, *local, default_search_path),
        Kind::CreateTable(create) => apply_table::create_table(state, create, &provenance),
        Kind::AlterTable {
            table,
            if_exists,
            only,
            mutation,
        } => {
            alter::apply(state, table, *if_exists, *only, mutation, &provenance);
        }
        Kind::AddColumn { .. } | Kind::AddConstraint { .. } => {
            pending.apply_or_defer(state, &event.kind, &provenance)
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
            only,
            default_expression,
        } => {
            columns::mutate_columns(state, table, column, *only, |column| {
                column.default_expression = default_expression.as_ref().map(ToString::to_string);
                column.default_ast.clone_from(default_expression);
            });
        }
        Kind::SetColumnNotNull {
            table,
            column,
            only,
            not_null,
        } => {
            columns::mutate_columns(state, table, column, *only, |column| {
                column.nullable = !*not_null;
            });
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
        } => apply_table::drop_table(state, table, *if_exists, *cascade, &provenance),
        Kind::CreateIndex(index) => indexes_sequences::create_index(state, index, &provenance),
        Kind::RenameIndex(index) => alter::rename_index(state, index, &provenance),
        Kind::AttachIndex(index) => alter::partition::attach_index(state, index, &provenance),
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
