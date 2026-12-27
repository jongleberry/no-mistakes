use super::{Kind, SqlQualifiedName, SqlSchemaConstraintDef};

#[derive(Default)]
pub(in crate::schema_state::replay) struct PendingAlterTable<'a> {
    pending_effects: Vec<(&'a Kind, bool)>,
    items: Vec<(
        &'a SqlQualifiedName,
        &'a SqlSchemaConstraintDef,
        bool,
        crate::schema_state::SchemaProvenance,
    )>,
    validations: Vec<(&'a SqlQualifiedName, &'a str, bool)>,
}

impl<'a> PendingAlterTable<'a> {
    pub(in crate::schema_state::replay) fn apply_or_defer(
        &mut self,
        state: &mut crate::schema_state::SchemaState,
        event: &'a Kind,
        provenance: &crate::schema_state::SchemaProvenance,
        unknown_path: bool,
    ) {
        use super::super::apply_table::{add_column, add_constraint, AddColumnOptions};
        // Check whether ADD COLUMN is skipped before installing its definition.
        if super::super::type_inventory::pending_alter(state, event) {
            let catalog_first = !unknown_path && state.catalog_first();
            self.pending_effects.push((event, catalog_first));
        }
        let (table, constraints, only) = match event {
            Kind::AddColumn {
                table,
                only,
                if_not_exists,
                column,
                constraints,
                ..
            } => {
                if super::super::guards::unresolved_column_target(state, event, provenance) {
                    return;
                }
                let options = AddColumnOptions {
                    only: *only,
                    if_not_exists: *if_not_exists,
                    unknown_path,
                };
                if !add_column(state, table, column, constraints, provenance, options) {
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
                self.items
                    .push((table, constraint, only, provenance.clone()));
            } else {
                add_constraint(state, table, only, constraint, provenance, unknown_path);
            }
        }
    }

    pub(in crate::schema_state::replay) fn defer_validation(
        &mut self,
        table: &'a SqlQualifiedName,
        name: &'a str,
        only: bool,
    ) {
        self.validations.push((table, name, only));
    }

    pub(in crate::schema_state::replay) fn flush(
        &mut self,
        state: &mut crate::schema_state::SchemaState,
    ) {
        // PostgreSQL binds all CHECKs in the ALTER before it runs column
        // volatile defaults or validations against existing rows, even across separate subcommands.
        // The argument types are those after every ALTER COLUMN TYPE in this statement.
        if self
            .pending_effects
            .drain(..)
            .any(|(event, catalog_first)| {
                super::super::type_inventory::alter_may_create_type(state, event, catalog_first)
            })
        {
            state.fresh_type_schemas.clear();
        }
        for (table, constraint, only, provenance) in self.items.drain(..) {
            super::super::apply_table::add_constraint(
                state,
                table,
                only,
                constraint,
                &provenance,
                false,
            );
        }
        for (table, name, only) in self.validations.drain(..) {
            super::super::apply_constraints::validate(state, table, name, only);
        }
    }
}

/// Apply the guard to the whole subcommand before queuing CHECK or DEFAULT effects.
/// The drop pass runs first and preserves the relative order of column additions.
pub(in crate::schema_state::replay) fn skip_existing_column(
    state: &mut crate::schema_state::SchemaState,
    event: &crate::schema_state::SqlSchemaEvent,
    file: &str,
) -> bool {
    let Kind::AddColumn {
        table,
        if_not_exists: true,
        column,
        addition,
        ..
    } = &event.kind
    else {
        return false;
    };
    let Some(key) = super::super::resolve::relation_key(state, table) else {
        return false;
    };
    let relation = &state.relations[&key];
    if !relation.coverage.columns.is_proven()
        || state.possibly_removed_tables.contains(&key)
        || (table.schema.is_none()
            && super::super::possible_tables::earlier_untracked_binding(state, &key.0, &key.1))
        || !relation
            .columns
            .iter()
            .any(|existing| existing.name == column.name)
    {
        return false;
    }
    if let [statement] = event.source_order.as_slice() {
        state
            .skipped_additions
            .entry(file.to_owned())
            .or_default()
            .insert((*statement, *addition));
    }
    true
}
