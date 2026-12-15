//! A later INHERIT or ATTACH cannot make earlier DDL recursive retroactively.
use super::TemporaryRelations;
use crate::idents::object_name_identity;
use sqlparser::ast::{AlterTableOperation as Op, Statement};
use std::sync::Arc;

impl TemporaryRelations {
    pub(super) fn track_parents(&mut self, statement: &Statement) {
        let parents = &mut self.state.pending_ddl.parents;
        match statement {
            Statement::CreateTable(table) if !table.temporary && !table.if_not_exists => {
                let links = table
                    .inherits
                    .iter()
                    .flatten()
                    .chain(&table.partition_of)
                    .map(object_name_identity)
                    .collect();
                Arc::make_mut(parents).insert(object_name_identity(&table.name), links);
            }
            Statement::Drop {
                names,
                object_type: sqlparser::ast::ObjectType::Table,
                ..
            } => {
                for name in names {
                    Arc::make_mut(parents).remove(&object_name_identity(name));
                }
            }
            Statement::AlterTable(table) => {
                let name = object_name_identity(&table.name);
                for op in &table.operations {
                    let (child, parent, attach) = match op {
                        Op::Inherit { parent } | Op::NoInherit { parent } => (
                            name.clone(),
                            object_name_identity(parent),
                            matches!(op, Op::Inherit { .. }),
                        ),
                        _ => {
                            let Some(child) = super::lifecycle::partition_relation(op) else {
                                continue;
                            };
                            (
                                child,
                                name.clone(),
                                matches!(
                                    op,
                                    Op::AttachPartition { .. } | Op::AttachPartitionOf { .. }
                                ),
                            )
                        }
                    };
                    if let Some(links) = Arc::make_mut(parents).get_mut(&child) {
                        if attach {
                            links.push(parent);
                        } else {
                            links.retain(|link| link != &parent);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
