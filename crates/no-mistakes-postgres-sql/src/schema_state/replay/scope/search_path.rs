use super::{Kind, SqlQualifiedName, SqlSchemaConstraintDef};

pub(in crate::schema_state::replay) fn depends_on_search_path(kind: &Kind) -> bool {
    match kind {
        Kind::CreateTable(_) | Kind::AddColumn { .. } | Kind::AddConstraint { .. } => {
            definition_depends_on_search_path(kind)
        }
        Kind::CreateSequence { .. } | Kind::AlterSequenceOwner { .. } => {
            ownership_depends_on_search_path(kind)
        }
        Kind::OpaqueAlter {
            table, partition, ..
        } => unqualified(table) || partition.iter().any(unqualified),
        Kind::CreateView {
            temporary: true, ..
        } => false,
        _ => event_target(kind).is_some_and(unqualified),
    }
}

fn unqualified(name: &SqlQualifiedName) -> bool {
    name.schema.is_none()
}

fn definition_depends_on_search_path(kind: &Kind) -> bool {
    fn dependent_fk(constraint: &SqlSchemaConstraintDef) -> bool {
        matches!(constraint, SqlSchemaConstraintDef::ForeignKey { referenced_table, .. } if unqualified(referenced_table))
    }
    match kind {
        Kind::CreateTable(table) => {
            !table.temporary && unqualified(&table.table)
                || table
                    .partition_of
                    .iter()
                    .chain(&table.inherits)
                    .any(unqualified)
                || table.constraints.iter().any(dependent_fk)
        }
        Kind::AddColumn {
            table, constraints, ..
        } => unqualified(table) || constraints.iter().any(dependent_fk),
        Kind::AddConstraint {
            table, constraint, ..
        } => unqualified(table) || dependent_fk(constraint),
        _ => unreachable!("only relation definition events"),
    }
}

fn ownership_depends_on_search_path(kind: &Kind) -> bool {
    let (name_dependent, owner) = match kind {
        Kind::CreateSequence {
            temporary,
            name,
            owned_by,
            ..
        } => (
            !temporary && unqualified(name),
            owned_by.as_ref().and_then(Option::as_ref),
        ),
        Kind::AlterSequenceOwner { name, owner, .. } => (unqualified(name), owner.as_ref()),
        _ => unreachable!("only sequence ownership events"),
    };
    name_dependent || owner.is_some_and(|parts| parts.len() == 2)
}

fn event_target(kind: &Kind) -> Option<&SqlQualifiedName> {
    match kind {
        Kind::ValidateConstraint { table, .. }
        | Kind::SetColumnDefault { table, .. }
        | Kind::SetColumnNotNull { table, .. }
        | Kind::AddColumnIdentity { table, .. }
        | Kind::DropTable { table, .. }
        | Kind::CommentTable { table, .. }
        | Kind::CommentColumn { table, .. } => Some(table),
        Kind::CreateIndex(index) => Some(&index.table),
        Kind::DropIndex { name, .. }
        | Kind::DropSequence { name, .. }
        | Kind::OpaqueIndex { name, .. }
        | Kind::CreateView { name, .. }
        | Kind::DropView { name }
        | Kind::AlterView { name, .. } => Some(name),
        Kind::Opaque { target, .. } => target.as_ref(),
        _ => None,
    }
}
