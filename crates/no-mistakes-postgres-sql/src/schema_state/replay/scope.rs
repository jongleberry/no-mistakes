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
    ctx: &mut super::columns::ReplayContext,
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
        super::apply_table::handle_opaque_rename(state, table, key.as_ref(), *if_exists, new_name);
    }
    if *if_exists && key.is_none() && !ctx.may_exist(table) {
        return;
    }
    if let Some(new_name) = rename_target {
        if let Some((src_schema, _)) = &key {
            ctx.note_possible_relation_key((src_schema.clone(), new_name.clone()));
        } else if let Some(schema) = &table.schema {
            ctx.note_possible_relation_key((schema.clone(), new_name.clone()));
        } else {
            ctx.note_ambiguous_name(new_name.clone());
        }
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
        bool,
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
        use super::apply_table::{add_column, add_constraint, AlterTarget};
        let (table, table_if_exists, constraints, only) = match event {
            Kind::AddColumn {
                table,
                table_if_exists,
                only,
                if_not_exists,
                column,
                constraints,
            } => {
                let target = AlterTarget {
                    table,
                    if_exists: *table_if_exists,
                    only: *only,
                };
                if !add_column(
                    state,
                    target,
                    *if_not_exists,
                    column,
                    constraints,
                    provenance,
                ) {
                    return;
                }
                (table, *table_if_exists, constraints.as_slice(), *only)
            }
            Kind::AddConstraint {
                table,
                table_if_exists,
                constraint,
                only,
            } => (
                table,
                *table_if_exists,
                std::slice::from_ref(constraint),
                *only,
            ),
            _ => unreachable!("only ALTER additions are deferred"),
        };
        for constraint in constraints {
            if matches!(constraint, SqlSchemaConstraintDef::ForeignKey { .. }) {
                self.items
                    .push((table, table_if_exists, constraint, only, provenance.line));
            } else {
                let target = AlterTarget {
                    table,
                    if_exists: table_if_exists,
                    only,
                };
                add_constraint(state, target, constraint, provenance);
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
        for (table, table_if_exists, constraint, only, line) in self.items.drain(..) {
            let provenance = crate::schema_state::SchemaProvenance::new(file, line);
            let target = super::apply_table::AlterTarget {
                table,
                if_exists: table_if_exists,
                only,
            };
            super::apply_table::add_constraint(state, target, constraint, &provenance);
        }
        for (table, name, only) in self.validations.drain(..) {
            super::apply_constraints::validate(state, table, name, only);
        }
    }
}
