use super::{identifier_parts, qualified_name, stored_key, Event};
use crate::erased_visit::VisitErased;
use crate::types::{SqlMigrationIndexEffect as Effect, SqlMigrationIndexOwner};
use sqlparser::ast::{
    AlterTable, AlterTableOperation as Operation, CreateIndex, CreateTable, DropBehavior, Expr,
    ObjectName, RenameTableNameKind, TableConstraint, Visitor,
};
use std::{collections::BTreeSet, ops::ControlFlow};

pub(super) fn index_owner(
    index: &CreateIndex,
    table: [String; 2],
    source_order: usize,
) -> SqlMigrationIndexOwner {
    let mut visitor = IndexColumns(index.include.iter().map(stored_key).collect());
    for column in &index.columns {
        let _ = column.column.expr.visit_erased(&mut visitor);
    }
    if let Some(predicate) = &index.predicate {
        let _ = predicate.visit_erased(&mut visitor);
    }
    SqlMigrationIndexOwner {
        source_order,
        table,
        columns: visitor.0,
    }
}

struct IndexColumns(BTreeSet<String>);

impl Visitor for IndexColumns {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        let name = match expr {
            Expr::Identifier(name) => Some(name),
            Expr::CompoundIdentifier(names) => names.last(),
            _ => None,
        };
        self.0.extend(name.map(stored_key));
        ControlFlow::Continue(())
    }
}

pub(super) fn record_parents(table: &CreateTable, name: [String; 2], out: &mut Vec<Event>) {
    let table_qualified = table.name.0.len() == 2;
    let parents = table.inherits.iter().flatten().chain(&table.partition_of);
    if !table.if_not_exists {
        out.push(Event::TableCreated {
            table: name.clone(),
            qualified: table_qualified && parents.clone().all(|parent| parent.0.len() == 2),
        });
    }
    for parent in table.inherits.iter().flatten() {
        out.push(inheritance(&name, parent, true, false, table_qualified));
    }
    if let Some(parent) = &table.partition_of {
        out.push(inheritance(&name, parent, true, true, table_qualified));
    }
}

fn inheritance(
    table: &[String; 2],
    parent: &ObjectName,
    add: bool,
    partition: bool,
    table_qualified: bool,
) -> Event {
    let qualified = table_qualified && parent.0.len() == 2;
    qualified_name(parent).map_or(Event::Reset, |parent| Event::TableInheritance {
        table: table.clone(),
        parent,
        add,
        partition,
        qualified,
    })
}

pub(super) fn record(alter: &AlterTable, out: &mut Vec<Event>) {
    let Some(table) = qualified_name(&alter.name) else {
        out.push(Event::Reset);
        return;
    };
    let table_qualified = alter.name.0.len() == 2;
    for operation in &alter.operations {
        let effect = match operation {
            Operation::Inherit { parent } | Operation::NoInherit { parent } => {
                out.push(inheritance(
                    &table,
                    parent,
                    matches!(operation, Operation::Inherit { .. }),
                    false,
                    table_qualified,
                ));
                continue;
            }
            Operation::AttachPartitionOf { partition, .. }
            | Operation::DetachPartitionOf { partition, .. } => {
                let qualified = table_qualified && partition.0.len() == 2;
                out.push(qualified_name(partition).map_or(Event::Reset, |partition| {
                    Event::TableInheritance {
                        table: partition,
                        parent: table.clone(),
                        add: matches!(operation, Operation::AttachPartitionOf { .. }),
                        partition: true,
                        qualified,
                    }
                }));
                continue;
            }
            Operation::DropColumn {
                drop_behavior: Some(DropBehavior::Cascade),
                ..
            }
            | Operation::DropConstraint {
                drop_behavior: Some(DropBehavior::Cascade),
                ..
            } => {
                out.push(Event::Reset);
                continue;
            }
            Operation::DropColumn { column_names, .. } => Effect::DropColumns {
                names: column_names.iter().map(stored_key).collect(),
                only: alter.only,
            },
            Operation::RenameColumn {
                old_column_name,
                new_column_name,
            } => Effect::RenameColumn {
                from: stored_key(old_column_name),
                to: stored_key(new_column_name),
            },
            Operation::RenameTable {
                table_name: RenameTableNameKind::To(name),
            } => {
                let Some([name]) = identifier_parts(name) else {
                    out.push(Event::Reset);
                    continue;
                };
                Effect::RenameTable([table[0].clone(), name])
            }
            Operation::DropConstraint { name, .. }
            | Operation::RenameConstraint { old_name: name, .. } => {
                Effect::InvalidateName(stored_key(name))
            }
            Operation::AddConstraint {
                constraint:
                    TableConstraint::PrimaryKeyUsingIndex(index)
                    | TableConstraint::UniqueUsingIndex(index),
                ..
            } if index
                .name
                .as_ref()
                .is_some_and(|name| stored_key(name) != stored_key(&index.index_name)) =>
            {
                Effect::InvalidateName(stored_key(&index.index_name))
            }
            _ => continue,
        };
        out.push(Event::AlterIndexOwner {
            table: table.clone(),
            effect,
            qualified: table_qualified,
        });
    }
}
