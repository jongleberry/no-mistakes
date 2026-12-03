use crate::schema_state::SqlSchemaEvent;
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

pub(super) fn affected_categories(
    kind: &crate::schema_state::SqlSchemaEventKind,
) -> Vec<crate::schema_state::SchemaCoverageCategory> {
    use crate::schema_state::{SchemaCoverageCategory as Cat, SqlSchemaEventKind as Kind};
    match kind {
        Kind::Auxiliary(event) => super::auxiliary::affected_categories(event),
        Kind::AlterTable { mutation, .. } => mutation.affected_categories(),
        Kind::RenameIndex(_) => vec![Cat::Constraints, Cat::Indexes],
        Kind::CreateIndex(_) | Kind::AttachIndex(_) | Kind::OpaqueIndex { .. } => {
            vec![Cat::Indexes]
        }
        Kind::DropIndex { cascade, .. } => {
            if *cascade {
                vec![Cat::Indexes, Cat::Constraints]
            } else {
                vec![Cat::Indexes]
            }
        }
        Kind::SetColumnDefault { .. } | Kind::CommentColumn { .. } | Kind::CommentTable { .. } => {
            vec![Cat::Columns]
        }
        Kind::AddColumn { .. }
        | Kind::AddConstraint { .. }
        | Kind::AddColumnIdentity { .. }
        | Kind::SetColumnNotNull { .. } => vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
        Kind::ValidateConstraint { .. } => vec![Cat::Constraints],
        Kind::Opaque { categories, .. } => categories.clone(),
        Kind::OpaqueAlter {
            categories,
            partition: None,
            invalidate_incoming_foreign_keys: false,
            ..
        } => categories.clone(),
        _ => Cat::ALL.to_vec(),
    }
}

pub(super) fn discard_temporary(state: &mut crate::schema_state::SchemaState) {
    state
        .relations
        .retain(|(schema, _), relation| !relation.temporary && schema != "pg_temp");
    state.sequences.retain(|(schema, _), _| schema != "pg_temp");
}
