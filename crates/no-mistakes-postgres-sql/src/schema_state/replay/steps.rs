mod inheritance_pair;
mod uncertain_temp;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SqlSchemaEvent, SqlSchemaEventKind as Kind,
};
use crate::types::SqlUnanalyzableStatement;
pub(super) use inheritance_pair::{inheritance_pair, restore_inheritance};
pub(in crate::schema_state::replay) use uncertain_temp::invalidate_uncertain_temp_shadow;
pub(super) use uncertain_temp::unqualified_target_name;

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
    state.attachment_coverage = None;
    state
        .relations
        .retain(|(schema, _), relation| !relation.temporary && schema != "pg_temp");
    state.retain_replayed_sequences(|(schema, _), _| schema != "pg_temp");
    state
        .possible_tables
        .retain(|(schema, _), _| schema != "pg_temp");
    state
        .possibly_removed_tables
        .retain(|(schema, _)| schema != "pg_temp");
    state.has_unmodeled_temp_tables = false;
    state.unmodeled_temp_names.clear();
}

pub(super) fn invalidate_temporary(
    state: &mut crate::schema_state::SchemaState,
    ctx: &mut super::columns::ReplayContext,
    provenance: &crate::schema_state::SchemaProvenance,
) {
    let reason = "conditional DISCARD TEMP may remove temporary objects";
    let temp_keys: Vec<_> = state
        .relations
        .iter()
        .filter(|((schema, _), rel)| rel.temporary || schema == "pg_temp")
        .map(|(key, _)| key.clone())
        .collect();
    for key in temp_keys {
        ctx.uncertain_temp_names.insert(key.1.clone());
        if let Some(rel) = state.relations.get_mut(&key) {
            for category in Cat::ALL {
                rel.mark_unknown(category, reason, provenance);
            }
            if let Some(view) = rel.view.as_mut() {
                view.possibly_removed = true;
            }
        }
    }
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

pub(super) fn invalidate_unknown_path_presence(state: &mut super::SchemaState, kind: &Kind) {
    use super::apply_table;
    use crate::schema_state::SqlSchemaTableMutation;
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
