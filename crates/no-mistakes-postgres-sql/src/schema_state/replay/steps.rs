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
        Kind::SetColumnDefault { .. } => &[Cat::Columns],
        Kind::CommentColumn { .. } => &[Cat::ColumnComments],
        Kind::CommentTable { .. } => &[Cat::TableComments],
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

pub(super) fn discard_temp_in_tx(
    state: &mut crate::schema_state::SchemaState,
    ctx: &mut super::columns::ReplayContext,
    tx: &mut super::columns::TxState,
) {
    discard_temporary(state);
    ctx.uncertain_temp_names.clear();
    tx.retain_live_commit_drops(state);
}

pub(super) fn discard_temporary(state: &mut crate::schema_state::SchemaState) {
    state.comment_targets.retain(|_, targets| {
        targets.remove("pg_temp");
        !targets.is_empty()
    });
    state.attachment_coverage = None;
    state.relations.retain(|key, relation| {
        let remove = relation.temporary || key.0 == "pg_temp";
        if remove {
            state.namespace_index.clear_relation(key);
        }
        !remove
    });
    state.retain_replayed_sequences(|(schema, _), _| schema != "pg_temp");
    state
        .possible_tables
        .retain(|(schema, _), _| schema != "pg_temp");
    state
        .possible_creation_kinds
        .retain(|(schema, _), _| schema != "pg_temp");
    state
        .possible_view_renames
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
        state.sync_relation_namespace(&key);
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
                super::apply_table::drop_resolved_key(state, temp_key, *cascade, provenance);
                tx.retain_live_commit_drops(state);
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

pub(super) fn invalidate_attachment_coverage(state: &mut super::SchemaState, kind: &Kind) {
    // Explicit attachments update coverage in place. CREATE INDEX separately
    // invalidates it if the new index can change partition attachments.
    if !matches!(
        kind,
        Kind::AttachIndex(_)
            | Kind::CreateIndex(_)
            | Kind::CommentTable { .. }
            | Kind::CommentColumn { .. }
    ) {
        state.attachment_coverage = None;
    }
}
