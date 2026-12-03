use crate::schema_state::{
    SchemaCoverageCategory as Cat, SqlSchemaEvent, SqlSchemaEventKind as Kind,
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

pub(super) fn discard_temporary(state: &mut crate::schema_state::SchemaState) {
    state
        .relations
        .retain(|(schema, _), relation| !relation.temporary && schema != "pg_temp");
    state.sequences.retain(|(schema, _), _| schema != "pg_temp");
}
