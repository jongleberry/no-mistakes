use crate::schema_state::{
    events, SchemaCoverageCategory as Cat, SchemaState, SqlSchemaEvent, SqlSchemaEventKind as Kind,
};
use crate::types::SqlUnanalyzableStatement;

pub(super) enum Step<'a> {
    Event(&'a SqlSchemaEvent),
    Unanalyzable(&'a SqlUnanalyzableStatement),
}

impl<'a> Step<'a> {
    pub(super) fn sort_key(&self) -> (&'a [usize], usize, u8) {
        match self {
            Self::Event(e) => (e.source_order.as_slice(), e.line, 0),
            Self::Unanalyzable(u) => (u.source_order.as_slice(), u.line, 1),
        }
    }
}

pub(super) fn affected_categories(kind: &Kind) -> Vec<Cat> {
    match kind {
        Kind::Auxiliary(event) => event.affected_categories(),
        Kind::AlterTable { mutation, .. } => mutation.affected_categories(),
        Kind::Opaque { categories, .. }
        | Kind::OpaqueAlter {
            categories,
            partition: None,
            invalidate_incoming_foreign_keys: false,
            ..
        } => categories.clone(),
        _ => direct_categories(kind).to_vec(),
    }
}

fn direct_categories(kind: &Kind) -> &'static [Cat] {
    match kind {
        Kind::RenameIndex(_) => &[Cat::Constraints, Cat::Indexes],
        Kind::DropIndex { cascade: true, .. } => &[Cat::Indexes, Cat::Constraints],
        Kind::CreateIndex(_)
        | Kind::AttachIndex(_)
        | Kind::OpaqueIndex { .. }
        | Kind::DropIndex { .. } => &[Cat::Indexes],
        Kind::SetColumnDefault { .. } | Kind::CommentColumn { .. } | Kind::CommentTable { .. } => {
            &[Cat::Columns]
        }
        Kind::AddColumn { .. }
        | Kind::AddConstraint { .. }
        | Kind::AddColumnIdentity { .. }
        | Kind::SetColumnNotNull { .. } => &[Cat::Columns, Cat::Constraints, Cat::Indexes],
        Kind::ValidateConstraint { .. } => &[Cat::Constraints],
        _ => &Cat::ALL,
    }
}

pub(super) fn default_search_path() -> Vec<String> {
    vec!["public".to_string()]
}

pub(super) fn init_state(
    ordered: &[(&str, &crate::types::SqlSchemaFileFacts)],
) -> crate::schema_state::SchemaState {
    crate::schema_state::SchemaState {
        migration_order: ordered
            .iter()
            .map(|(path, _)| (*path).to_string())
            .collect(),
        search_path: default_search_path(),
        ..crate::schema_state::SchemaState::default()
    }
}

pub(super) fn discard_temporary(state: &mut crate::schema_state::SchemaState) {
    state
        .relations
        .retain(|(schema, _), relation| !relation.temporary && schema != "pg_temp");
    state.index_owners.discard_temporary(&state.relations);
    state.sequences.retain(|(schema, _), _| schema != "pg_temp");
    state.has_unmodeled_temp_tables = false;
    state.unmodeled_temp_names.clear();
}

pub(super) fn drop_unqualified_temp(
    state: &mut crate::schema_state::SchemaState,
    tx: &mut super::columns::TxState,
    kind: &crate::schema_state::SqlSchemaEventKind,
    provenance: &crate::schema_state::SchemaProvenance,
) -> bool {
    match kind {
        crate::schema_state::SqlSchemaEventKind::DropTable { table, cascade, .. }
            if table.schema.is_none() =>
        {
            let temp_key = ("pg_temp".to_string(), table.name.clone());
            if state.relations.contains_key(&temp_key) {
                tx.clear_commit_drop(&temp_key);
                super::apply_table::drop_resolved_key(state, temp_key, *cascade, provenance);
                return true;
            }
        }
        crate::schema_state::SqlSchemaEventKind::DropSequence {
            name,
            if_exists,
            cascade,
        } if name.schema.is_none() => {
            let temp_key = ("pg_temp".to_string(), name.name.clone());
            if state.sequences.contains_key(&temp_key) {
                let target = crate::schema_state::SqlQualifiedName {
                    schema: Some("pg_temp".to_string()),
                    name: name.name.clone(),
                };
                super::indexes_sequences::ownership::drop_sequence(
                    state, &target, *if_exists, *cascade, provenance,
                );
                return true;
            }
        }
        _ => {}
    }
    false
}

pub(super) fn invalidate_unknown_path_presence(
    state: &mut SchemaState,
    kind: &events::SqlSchemaEventKind,
) {
    use events::{SqlSchemaEventKind as Kind, SqlSchemaTableMutation};
    match kind {
        Kind::CreateTable(create) if !create.temporary => {
            if create.table.schema.is_none() {
                state.unmodeled_temp_names.insert(create.table.name.clone());
            }
            super::apply_table::invalidate_dropped_name(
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
            && super::apply_table::is_proven_absent(state, table)) =>
        {
            super::apply_table::mark_unmodeled_temp_rename(state, table, None);
            super::apply_table::invalidate_dropped_name(state, table.schema.as_deref(), new);
        }
        Kind::Opaque { table_presence, .. } => {
            super::apply_table::invalidate_opaque_presence(state, table_presence, true);
        }
        _ => {}
    }
}
