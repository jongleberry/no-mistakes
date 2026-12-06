use crate::schema_state::events::{
    SqlQualifiedName, SqlSchemaConstraintDef, SqlSchemaEventKind as Kind,
};

mod search_path;
pub(super) use search_path::depends_on_search_path;

pub(super) fn qualified_alter_target(kind: &Kind) -> Option<&SqlQualifiedName> {
    match kind {
        Kind::AddColumn { table, .. } | Kind::AddConstraint { table, .. }
            if table.schema.is_some() =>
        {
            Some(table)
        }
        _ => None,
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
    let filtered;
    let applied = if key
        .as_ref()
        .is_some_and(|k| state.relations[k].partition_key.is_none())
        && reason == "unmodeled ALTER TABLE column rename"
    {
        filtered = categories
            .iter()
            .copied()
            .filter(|cat| *cat != Cat::Partitions)
            .collect::<Vec<_>>();
        filtered.as_slice()
    } else {
        categories.as_slice()
    };
    apply_opaque(state, Some(table), applied, reason, provenance);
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
        views: &std::collections::BTreeSet<(String, String)>,
        event: &'a Kind,
        provenance: &crate::schema_state::SchemaProvenance,
    ) {
        use super::apply_table::{add_column, add_constraint};
        let (table, constraints) = match event {
            Kind::AddColumn {
                table,
                if_not_exists,
                column,
                constraints,
                ..
            } => {
                if !add_column(
                    state,
                    views,
                    table,
                    *if_not_exists,
                    column,
                    constraints,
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
                add_constraint(state, views, table, constraint, provenance);
            }
        }
    }

    pub(super) fn flush(
        &mut self,
        state: &mut crate::schema_state::SchemaState,
        views: &std::collections::BTreeSet<(String, String)>,
        file: &str,
    ) {
        for (table, constraint, line) in self.items.drain(..) {
            let provenance = crate::schema_state::SchemaProvenance::new(file, line);
            super::apply_table::add_constraint(state, views, table, constraint, &provenance);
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
