use crate::schema_state::events::{
    SqlQualifiedName, SqlSchemaConstraintDef, SqlSchemaEventKind as Kind,
};

pub(super) fn depends_on_search_path(kind: &Kind) -> bool {
    let unqualified = |name: &SqlQualifiedName| name.schema.is_none();
    let dependent_fk = |constraint: &SqlSchemaConstraintDef| matches!(constraint, SqlSchemaConstraintDef::ForeignKey { referenced_table, .. } if unqualified(referenced_table));
    match kind {
        Kind::CreateTable(table) => {
            unqualified(&table.table)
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
        Kind::ValidateConstraint { table, .. }
        | Kind::SetColumnDefault { table, .. }
        | Kind::SetColumnNotNull { table, .. }
        | Kind::AddColumnIdentity { table, .. }
        | Kind::DropTable { table, .. }
        | Kind::CommentTable { table, .. }
        | Kind::CommentColumn { table, .. } => unqualified(table),
        Kind::OpaqueAlter {
            table, partition, ..
        } => unqualified(table) || partition.iter().any(unqualified),
        Kind::CreateIndex(index) => unqualified(&index.table),
        Kind::DropIndex { name, .. }
        | Kind::DropSequence { name, .. }
        | Kind::OpaqueIndex { name, .. } => unqualified(name),
        Kind::CreateSequence { name, owned_by, .. } => {
            unqualified(name)
                || owned_by
                    .as_ref()
                    .and_then(Option::as_ref)
                    .is_some_and(|owner| owner.len() == 2)
        }
        Kind::AlterSequenceOwner { name, owner, .. } => {
            unqualified(name) || owner.as_ref().is_some_and(|owner| owner.len() == 2)
        }
        Kind::Opaque { target, .. } => target.as_ref().is_some_and(unqualified),
        Kind::BeginTransaction
        | Kind::DiscardSession
        | Kind::CommitTransaction { .. }
        | Kind::SearchPath { .. }
        | Kind::UnknownSearchPath { .. } => false,
    }
}

pub(super) fn opaque_alter(
    state: &mut crate::schema_state::SchemaState,
    kind: &Kind,
    provenance: &crate::schema_state::SchemaProvenance,
) {
    use super::resolve::{apply_opaque, relation_key};
    use crate::schema_state::SchemaCoverageCategory as Cat;
    let Kind::OpaqueAlter {
        table,
        if_exists,
        categories,
        reason,
        partition,
        invalidate_incoming_foreign_keys,
    } = kind
    else {
        unreachable!("only opaque ALTER events");
    };
    let key = relation_key(state, table);
    if *if_exists && key.is_none() {
        return;
    }
    apply_opaque(state, Some(table), categories, reason, provenance);
    if *invalidate_incoming_foreign_keys {
        super::dependencies::invalidate_referencing_constraints(
            state,
            key,
            "ALTER TABLE may change dependent foreign keys",
            provenance,
        );
    }
    if let Some(partition) = partition {
        apply_opaque(
            state,
            Some(partition),
            &[
                Cat::Partitions,
                Cat::Indexes,
                Cat::Constraints,
                Cat::Columns,
                Cat::Triggers,
            ],
            reason,
            provenance,
        );
    }
}

#[derive(Default)]
pub(super) struct PendingForeignKeys<'a> {
    items: Vec<(&'a SqlQualifiedName, &'a SqlSchemaConstraintDef, usize)>,
}

impl<'a> PendingForeignKeys<'a> {
    pub(super) fn apply_or_defer(
        &mut self,
        state: &mut crate::schema_state::SchemaState,
        event: &'a Kind,
        provenance: &crate::schema_state::SchemaProvenance,
    ) {
        use super::apply_table::{add_column, add_constraint};
        let (table, constraints) = match event {
            Kind::AddColumn {
                table,
                table_if_exists,
                if_not_exists,
                column,
                constraints,
            } => {
                if !add_column(
                    state,
                    table,
                    *table_if_exists,
                    *if_not_exists,
                    column,
                    provenance,
                ) {
                    return;
                }
                (table, constraints.as_slice())
            }
            Kind::AddConstraint {
                table, constraint, ..
            } => (table, std::slice::from_ref(constraint)),
            _ => unreachable!("only ALTER additions are deferred"),
        };
        for constraint in constraints {
            if matches!(constraint, SqlSchemaConstraintDef::ForeignKey { .. }) {
                self.items.push((table, constraint, provenance.line));
            } else {
                add_constraint(state, table, false, constraint, provenance);
            }
        }
    }

    pub(super) fn flush(&mut self, state: &mut crate::schema_state::SchemaState, file: &str) {
        for (table, constraint, line) in self.items.drain(..) {
            let provenance = crate::schema_state::SchemaProvenance::new(file, line);
            super::apply_table::add_constraint(state, table, false, constraint, &provenance);
        }
    }
}

pub(super) fn apply_comment(
    state: &mut crate::schema_state::SchemaState,
    kind: &Kind,
    provenance: crate::schema_state::SchemaProvenance,
) {
    use super::resolve;
    match kind {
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
        _ => unreachable!("comment events only"),
    }
}
