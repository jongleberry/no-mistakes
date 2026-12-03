use super::events::SqlSchemaEvent;
use super::model::SchemaProvenance;
use super::SchemaState;
use crate::migration_order::cmp_sql_rel;
use crate::types::{SqlSchemaFileFacts, SqlUnanalyzableStatement};
use std::collections::BTreeMap;

mod apply_constraints;
mod apply_table;
mod columns;
mod indexes_sequences;
mod resolve;

pub(super) fn replay_files(files: &[(&str, &SqlSchemaFileFacts)]) -> SchemaState {
    let mut ordered: Vec<_> = files.to_vec();
    ordered.sort_by(|left, right| cmp_sql_rel(left.0, right.0));
    let mut state = SchemaState {
        migration_order: ordered
            .iter()
            .map(|(path, _)| (*path).to_string())
            .collect(),
        search_path: default_search_path(),
        relations: BTreeMap::new(),
        sequences: BTreeMap::new(),
        opaque_statements: Vec::new(),
    };
    for (file, facts) in ordered {
        state.search_path = default_search_path();
        replay_file(&mut state, file, facts.ddl_facts());
        state
            .relations
            .retain(|(schema, _), rel| !rel.temporary && schema != "pg_temp");
        state.sequences.retain(|(schema, _), _| schema != "pg_temp");
    }
    state
}

fn default_search_path() -> Vec<String> {
    vec!["public".to_string()]
}

enum Step<'a> {
    Event(&'a SqlSchemaEvent),
    Unanalyzable(&'a SqlUnanalyzableStatement),
}

impl<'a> Step<'a> {
    fn sort_key(&self) -> (&[usize], usize, u8) {
        match self {
            Self::Event(e) => (e.source_order.as_slice(), e.line, 0),
            Self::Unanalyzable(u) => (u.source_order.as_slice(), u.line, 1),
        }
    }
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
    for step in steps {
        match step {
            Step::Event(event) => apply_event(state, &mut tx, file, event),
            Step::Unanalyzable(stmt) => resolve::apply_unanalyzable(state, file, stmt),
        }
    }
}

fn apply_event(
    state: &mut SchemaState,
    tx: &mut columns::TxState,
    file: &str,
    event: &SqlSchemaEvent,
) {
    use super::events::SqlSchemaEventKind as Kind;
    let provenance = SchemaProvenance::new(file, event.line);
    match &event.kind {
        Kind::BeginTransaction => tx.begin(),
        Kind::CommitTransaction { chain } => tx.commit(state, *chain),
        Kind::SearchPath {
            schemas,
            default,
            local,
        } => tx.set_search_path(state, schemas, *default, *local, default_search_path),
        Kind::CreateTable(create) => apply_table::create_table(state, create, &provenance),
        Kind::AddColumn {
            table,
            table_if_exists,
            if_not_exists,
            column,
            constraints,
        } => apply_table::add_column(
            state,
            table,
            *table_if_exists,
            *if_not_exists,
            column,
            constraints,
            &provenance,
        ),
        Kind::AddConstraint {
            table,
            table_if_exists,
            constraint,
        } => apply_table::add_constraint(state, table, *table_if_exists, constraint, &provenance),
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
        } => apply_table::drop_table(state, table, *if_exists, *cascade, &provenance),
        Kind::CreateIndex(index) => indexes_sequences::create_index(state, index, &provenance),
        Kind::DropIndex { name, cascade, .. } => {
            indexes_sequences::drop_index(state, name, *cascade, &provenance)
        }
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
        Kind::CommentTable { table, comment } => {
            if let Some(rel) = resolve::existing_mut(state, table) {
                rel.comment = comment.clone();
                rel.comment_provenance = comment.as_ref().map(|_| provenance);
            }
        }
        Kind::CommentColumn {
            table,
            column,
            comment,
        } => {
            if let Some(col) = resolve::column_mut(state, table, column) {
                col.comment = comment.clone();
                col.comment_provenance = comment.as_ref().map(|_| provenance);
            }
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
