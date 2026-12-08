use crate::schema_state::events::{
    SqlQualifiedName, SqlSchemaConstraintDef, SqlSchemaEventKind as Kind,
};

mod search_path;
pub(super) use search_path::{depends_on_search_path, unqualified};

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
    use super::resolve::{apply_opaque, descendant_closure, relation_key};
    use crate::schema_state::SchemaCoverageCategory as Cat;
    let Kind::OpaqueAlter {
        table,
        if_exists,
        only,
        categories,
        reason,
        partition,
        invalidate_incoming_foreign_keys,
        rename_target,
    } = kind
    else {
        unreachable!("only opaque ALTER events");
    };
    let key = relation_key(state, table);
    if let Some(new_name) = rename_target {
        let proven_absent =
            *if_exists && key.is_none() && super::apply_table::is_proven_absent(state, table);
        if !proven_absent {
            let schema = key
                .as_ref()
                .map(|(schema, _)| schema.as_str())
                .or(table.schema.as_deref());
            super::apply_table::invalidate_dropped_name(state, schema, new_name);
        }
    }
    if *if_exists && key.is_none() {
        return;
    }
    apply_opaque(state, Some(table), categories, reason, provenance);
    if let Some(target) = key.clone().filter(|_| !only) {
        for child in descendant_closure(state, target, true).into_iter().skip(1) {
            let relation = state
                .relations
                .get_mut(&child)
                .expect("existing descendant");
            for category in categories {
                relation
                    .coverage
                    .mark_unknown(*category, reason, provenance);
            }
        }
    }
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
    items: Vec<(
        &'a SqlQualifiedName,
        &'a SqlSchemaConstraintDef,
        bool,
        usize,
    )>,
    validations: Vec<(&'a SqlQualifiedName, &'a str, bool)>,
}

impl<'a> PendingForeignKeys<'a> {
    pub(super) fn apply_or_defer(
        &mut self,
        state: &mut crate::schema_state::SchemaState,
        event: &'a Kind,
        provenance: &crate::schema_state::SchemaProvenance,
    ) {
        use super::apply_table::{add_column, add_constraint};
        let (table, constraints, only) = match event {
            Kind::AddColumn {
                table,
                only,
                if_not_exists,
                column,
                constraints,
                ..
            } => {
                if !add_column(
                    state,
                    table,
                    *only,
                    *if_not_exists,
                    column,
                    constraints,
                    provenance,
                ) {
                    return;
                }
                (table, constraints.as_slice(), *only)
            }
            Kind::AddConstraint {
                table,
                constraint,
                only,
                ..
            } => (table, std::slice::from_ref(constraint), *only),
            _ => unreachable!("only ALTER additions are deferred"),
        };
        for constraint in constraints {
            if matches!(constraint, SqlSchemaConstraintDef::ForeignKey { .. }) {
                self.items.push((table, constraint, only, provenance.line));
            } else {
                add_constraint(state, table, only, constraint, provenance);
            }
        }
    }

    pub(super) fn defer_validation(
        &mut self,
        table: &'a SqlQualifiedName,
        name: &'a str,
        only: bool,
    ) {
        self.validations.push((table, name, only));
    }

    pub(super) fn flush(&mut self, state: &mut crate::schema_state::SchemaState, file: &str) {
        for (table, constraint, only, line) in self.items.drain(..) {
            let provenance = crate::schema_state::SchemaProvenance::new(file, line);
            super::apply_table::add_constraint(state, table, only, constraint, &provenance);
        }
        for (table, name, only) in self.validations.drain(..) {
            super::apply_constraints::validate(state, table, name, only);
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
