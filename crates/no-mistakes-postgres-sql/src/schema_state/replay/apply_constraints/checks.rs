use crate::erased_visit_mut::VisitMutErased;
use crate::idents::ident_key;
use crate::schema_state::{SchemaCheckConstraint, SchemaCoverageCategory as Cat, SchemaRelation};
use sqlparser::ast::{Expr, VisitorMut};
use std::collections::btree_map::Entry;
use std::ops::ControlFlow;

pub(super) fn insert_check(relation: &mut SchemaRelation, mut check: SchemaCheckConstraint) {
    if let Some(expression) = &mut check.expression {
        let _ = expression.visit_mut_erased(&mut ColumnOwner {
            schema: &relation.schema,
            table: &relation.name,
        });
        check.definition = check_definition(expression, check.no_inherit);
    }
    match relation.check_constraints.entry(check.name.clone()) {
        Entry::Vacant(entry) => {
            entry.insert(check);
        }
        Entry::Occupied(mut entry) => {
            let existing = entry.get_mut();
            if existing.definition != check.definition || (!existing.validated && check.validated) {
                relation.coverage.mark_unknown(
                    Cat::Constraints,
                    "local CHECK definition conflicts with inherited constraint",
                    &check.provenance,
                );
            } else {
                existing.local = true;
            }
        }
    }
}

pub(in crate::schema_state::replay) fn check_definition(
    expression: &Expr,
    no_inherit: bool,
) -> String {
    let suffix = if no_inherit { " NO INHERIT" } else { "" };
    format!("CHECK ({expression}){suffix}")
}

struct ColumnOwner<'a> {
    schema: &'a str,
    table: &'a str,
}

impl VisitorMut for ColumnOwner<'_> {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<Self::Break> {
        if let Expr::CompoundIdentifier(parts) = expr {
            let owned_column = match parts.as_slice() {
                [table, column] if ident_key(table) == self.table => Some(column),
                [schema, table, column]
                    if ident_key(schema) == self.schema && ident_key(table) == self.table =>
                {
                    Some(column)
                }
                _ => None,
            };
            if let Some(column) = owned_column {
                *expr = Expr::Identifier(column.clone());
            }
        }
        ControlFlow::Continue(())
    }
}

pub(in crate::schema_state::replay) fn inherit(
    destination: &mut SchemaRelation,
    parent: &SchemaRelation,
) {
    for (name, check) in &parent.check_constraints {
        if check.no_inherit {
            continue;
        }
        if let Some(existing) = destination.check_constraints.get_mut(name) {
            existing.inheritance_count += 1;
            if existing.definition != check.definition {
                destination.coverage.mark_unknown(
                    Cat::Constraints,
                    "inherited CHECK definitions conflict",
                    &destination.provenance,
                );
            }
        } else {
            let mut check = check.copy_at(&destination.provenance);
            check.validated = true;
            check.local = false;
            check.inheritance_count = 1;
            destination.check_constraints.insert(name.clone(), check);
        }
    }
}
