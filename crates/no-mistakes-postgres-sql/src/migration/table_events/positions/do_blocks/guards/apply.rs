use super::CatalogGuard;
use crate::schema_state::{ConstraintGuard, SqlQualifiedName, SqlSchemaEventKind as Kind};
use sqlparser::ast::Statement;

impl CatalogGuard {
    pub(in crate::migration) fn apply(&self, statement: &Statement, event: &mut Kind) -> bool {
        // One extracted event is insufficient if other ALTER operations were unsupported.
        if matches!(statement, Statement::AlterTable(alter) if alter.operations.len() != 1) {
            return false;
        }
        match (self, event) {
            (
                Self::Constraint {
                    name,
                    relation,
                    catalog_qualified,
                },
                Kind::AddConstraint {
                    table,
                    constraint,
                    guard,
                    ..
                },
            ) if constraint.name() == Some(name)
                && relation
                    .as_ref()
                    .is_none_or(|relation| relation.name == table.name) =>
            {
                *guard = Some(ConstraintGuard {
                    relation: relation.clone(),
                    catalog_qualified: *catalog_qualified,
                });
            }
            (
                Self::Table {
                    schema,
                    name,
                    binding,
                },
                Kind::CreateTable(create),
            ) if !create.temporary && matches_name(&create.table, schema, name) => {
                create.catalog_guard = Some(*binding);
            }
            (
                Self::Index {
                    binding,
                    schema,
                    table,
                    name,
                },
                Kind::CreateIndex(create),
            ) if !create.ast.concurrently
                && matches_name(&create.table, schema, table)
                && create
                    .name
                    .as_ref()
                    .is_some_and(|index| index.name == *name) =>
            {
                create.catalog_guard = Some(*binding);
            }
            (
                Self::Column {
                    schema,
                    table,
                    name,
                },
                Kind::AddColumn {
                    table: target,
                    column,
                    if_not_exists,
                    catalog_guard,
                    ..
                },
            ) if matches_name(target, schema, table) && column.name == *name => {
                *if_not_exists = true;
                *catalog_guard = true;
            }
            _ => return false,
        }
        true
    }
}

fn matches_name(target: &SqlQualifiedName, schema: &str, name: &str) -> bool {
    target.schema.as_deref() == Some(schema) && target.name == name
}
