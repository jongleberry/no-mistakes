//! A later INHERIT or ATTACH cannot make earlier DDL recursive retroactively.
use super::TemporaryRelations;
use crate::idents::{object_name_identity, relation_part_key, relation_suffix_key};
use crate::statement_facts::{SqlParentLinks, SqlRelationPresence as Presence};
use sqlparser::ast::{AlterTableOperation as Op, ObjectType, Statement};
use std::{collections::BTreeMap, sync::Arc};

mod rename;
use crate::statement_facts::SqlParentEdge;
use rename::{destination, rename};

impl TemporaryRelations {
    pub(super) fn blocked_rename(&self, statement: &Statement) -> bool {
        use sqlparser::ast::RenameTableNameKind::{As, To};
        let Statement::AlterTable(table) = statement else {
            return false;
        };
        let [Op::RenameTable {
            table_name: To(new) | As(new),
        }] = table.operations.as_slice()
        else {
            return false;
        };
        let presence = &self.state.pending_ddl.presence;
        let path = self.state.search_path.as_deref().unwrap_or_default();
        let old = resolve(presence, path, object_name_identity(&table.name));
        let new = destination(&old, object_name_identity(new));
        // A bare DROP may predate a qualified recreation on the default path.
        table.if_exists
            && relation_suffix_key(&old) != old
            && (presence.get(&old) == Some(&Presence::Absent)
                || presence.get(&new).is_some_and(Presence::occupied))
    }

    fn temp_can_bind(&self, name: &str) -> bool {
        let Some(temp) = self.possible_temporary(name) else {
            return false;
        };
        // A locally established relation ahead of pg_temp wins even when
        // the temporary namesake's lifetime is uncertain.
        !temp.earlier_schemas.iter().any(|schema| {
            let key = format!("{}.{name}", relation_part_key(schema));
            self.state
                .pending_ddl
                .presence
                .get(&key)
                .is_some_and(Presence::occupied)
        })
    }

    pub(super) fn track_parents(&mut self, statement: &Statement) {
        if let Statement::Drop {
            names,
            object_type: kind @ (ObjectType::Table | ObjectType::View),
            ..
        } = statement
        {
            for name in names {
                let name = object_name_identity(name);
                // A bare view drop may resolve to a temporary or catalog-only view.
                if *kind == ObjectType::View && relation_suffix_key(&name) == name {
                    continue;
                }
                if !self.temp_can_bind(&name) {
                    let pending = &mut self.state.pending_ddl;
                    let path = self.state.search_path.as_deref().unwrap_or_default();
                    let name = resolve(&pending.presence, path, name);
                    Arc::make_mut(&mut pending.parents).remove(&name);
                    rename::index(&mut self.state.namesakes, &name);
                    Arc::make_mut(&mut pending.presence).insert(name, Presence::Absent);
                }
            }
            return;
        }
        let temporary = matches!(statement, Statement::AlterTable(table)
            if self.temp_can_bind(&object_name_identity(&table.name)));
        let pending = &mut self.state.pending_ddl;
        let parents = &mut pending.parents;
        let edge = |parent, attached, sequence, presence| SqlParentEdge {
            parent,
            attached,
            sequence,
            history_len: pending.changes.len(),
            path: (!self.state.unknown_path)
                .then(|| self.state.search_path.clone().unwrap_or_default()),
            presence,
        };
        let path = self.state.search_path.as_deref().unwrap_or_default();
        match statement {
            // Qualified pg_temp can supply a LIKE copy but no permanent ancestry.
            Statement::CreateTable(table)
                if !table.temporary && !super::temporary_name(&table.name) =>
            {
                let edges = table
                    .inherits
                    .iter()
                    .flatten()
                    .chain(&table.partition_of)
                    .map(|name| resolve(&pending.presence, path, object_name_identity(name)))
                    .map(|name| edge(name, true, pending.edge_sequence, pending.presence.clone()))
                    .collect();
                let mut name = object_name_identity(&table.name);
                let bare = relation_suffix_key(&name) == name;
                if let Some(schema) = path.first().filter(|_| bare) {
                    name = format!("{}.{name}", relation_part_key(schema));
                }
                let presence = Arc::make_mut(&mut pending.presence);
                let previous = presence.get(&name);
                if table.if_not_exists && previous.is_some_and(Presence::occupied) {
                    return;
                }
                let status = Presence::created(bare, table.if_not_exists, previous);
                rename::index(&mut self.state.namesakes, &name);
                let previous = presence.insert(name.clone(), status);
                if !table.if_not_exists || previous == Some(Presence::Absent) {
                    Arc::make_mut(parents).insert(name, SqlParentLinks { local: true, edges });
                }
            }
            Statement::AlterTable(table) if !temporary => {
                let name = object_name_identity(&table.name);
                let name = resolve(&pending.presence, path, name);
                for op in &table.operations {
                    let (child, parent, attach) = match op {
                        Op::RenameTable { table_name } => {
                            use sqlparser::ast::RenameTableNameKind::{As, To};
                            let (To(new) | As(new)) = table_name;
                            let presence = Arc::make_mut(&mut pending.presence);
                            let new = destination(&name, object_name_identity(new));
                            rename::candidates(&self.state.namesakes, presence, &name, &new, path);
                            let status = match (table.if_exists, presence.get(&name)) {
                                (true, Some(Presence::Absent)) => continue,
                                (true, None) => Presence::IfPresent(name.clone()),
                                (true, Some(status)) => status.clone(),
                                _ => Presence::Present,
                            };
                            // A successful rename cannot overwrite a live destination.
                            if presence.get(&new).is_some_and(Presence::occupied) {
                                continue;
                            }
                            rename(Arc::make_mut(parents), &name, &new);
                            presence.insert(name.clone(), Presence::Absent);
                            rename::index(&mut self.state.namesakes, &new);
                            presence.insert(new, status);
                            continue;
                        }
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
                    let child = resolve(&pending.presence, path, child);
                    let parent = resolve(&pending.presence, path, parent);
                    pending.edge_sequence += 1;
                    let links = Arc::make_mut(parents).entry(child).or_default();
                    links.edges.push(edge(
                        parent,
                        attach,
                        pending.edge_sequence,
                        pending.presence.clone(),
                    ));
                }
            }
            _ => {}
        }
    }
}

pub(super) fn resolve(
    presence: &BTreeMap<String, Presence>,
    path: &[String],
    name: String,
) -> String {
    if relation_suffix_key(&name) != name {
        return name;
    }
    for schema in path {
        let key = format!("{}.{name}", relation_part_key(schema));
        match presence.get(&key) {
            Some(Presence::Absent) => continue,
            Some(Presence::RenameCandidate) => break,
            Some(_) => return key,
            // A later local namesake cannot rule out a catalog-only table here.
            None if path.len() == 1 => return key,
            None => break,
        }
    }
    name
}
#[cfg(test)]
mod tests;
