use crate::schema_state::events::{
    SqlQualifiedName, SqlSchemaConstraintDef, SqlSchemaEventKind as Kind,
};

mod coverage;
mod partition;
pub(super) mod partition_rename;
mod search_path;
pub(super) use coverage::{mark_index_change, mark_table_change};
pub(super) use partition::mark_opaque_partition;
pub(super) use search_path::{depends_on_search_path, unqualified};

pub(super) fn qualified_alter_target(kind: &Kind) -> Option<(&SqlQualifiedName, bool)> {
    match kind {
        Kind::AddColumn { table, only, .. } | Kind::AddConstraint { table, only, .. }
            if table.schema.is_some() =>
        {
            Some((table, *only))
        }
        _ => None,
    }
}

pub(super) fn opaque_alter(
    state: &mut crate::schema_state::SchemaState,
    kind: &Kind,
    provenance: &crate::schema_state::SchemaProvenance,
) {
    use super::resolve::relation_key;
    let Kind::OpaqueAlter {
        table,
        if_exists,
        only,
        categories,
        reason,
        invalidate_incoming_foreign_keys,
        rename_target,
        ..
    } = kind
    else {
        unreachable!("only opaque ALTER events");
    };
    let key = relation_key(state, table);
    if let Some(new_name) = rename_target {
        super::apply_table::handle_opaque_rename(state, table, key.as_ref(), *if_exists, new_name);
        if key.as_ref().is_some_and(|old| {
            partition_rename::retain_candidates(
                state,
                old,
                (old.0.clone(), new_name.clone()),
                provenance,
            )
        }) {
            return;
        }
    }
    if *if_exists
        && key.is_none()
        && super::possible_tables::bindings(state, table)
            .iter()
            .all(|candidate| !state.possible_tables.contains_key(candidate))
    {
        return;
    }
    mark_table_change(state, table, *only, categories, reason, provenance);
    if *invalidate_incoming_foreign_keys {
        let targets = key.map_or_else(
            || super::possible_tables::bindings(state, table),
            |known| vec![known],
        );
        let reason = "ALTER TABLE may change dependent foreign keys";
        if targets.is_empty() {
            super::dependencies::invalidate_referencing_constraints(
                state, None, reason, provenance,
            );
        }
        let targets = if rename_target.is_some() {
            targets.into_iter().collect()
        } else {
            super::dependencies::possible_partition_descendants(state, targets)
        };
        for target in targets {
            super::dependencies::invalidate_referencing_constraints(
                state,
                Some(target),
                reason,
                provenance,
            );
        }
    }
    mark_opaque_partition(state, kind, provenance);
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
