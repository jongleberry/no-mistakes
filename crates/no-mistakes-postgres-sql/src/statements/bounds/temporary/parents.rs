//! A later INHERIT or ATTACH cannot make earlier DDL recursive retroactively.
mod affected;
use super::TemporaryRelations;
use crate::idents::{object_name_identity, relation_part_key, relation_suffix_key};
use crate::statement_facts::SqlRelationPresence as Presence;
use affected::affected;
use sqlparser::ast::{AlterTableOperation as Op, Statement};
use std::collections::BTreeMap;
use std::sync::Arc;

impl TemporaryRelations {
    fn temp_can_bind(&self, name: &str) -> bool {
        let Some(temp) = self.possible_temporary(name) else {
            return false;
        };
        // A locally established relation ahead of pg_temp wins even when
        // the temporary namesake's lifetime is uncertain.
        !temp.earlier_schemas.iter().any(|schema| {
            let key = format!("{}.{name}", relation_part_key(schema));
            self.state.pending_ddl.presence.get(&key) == Some(&Presence::Present)
        })
    }

    pub(super) fn track_parents(&mut self, statement: &Statement) {
        if let Statement::Drop {
            names,
            object_type: sqlparser::ast::ObjectType::Table,
            ..
        } = statement
        {
            for name in names {
                let name = object_name_identity(name);
                if !self.temp_can_bind(&name) {
                    let pending = &mut self.state.pending_ddl;
                    let path = self.state.search_path.as_deref().unwrap_or_default();
                    let name = resolve(&pending.presence, path, name);
                    Arc::make_mut(&mut pending.parents).remove(&name);
                    Arc::make_mut(&mut pending.presence).insert(name, Presence::Absent);
                }
            }
            return;
        }
        let temporary = matches!(statement, Statement::AlterTable(table)
            if self.temp_can_bind(&object_name_identity(&table.name)));
        let pending = &mut self.state.pending_ddl;
        let parents = &mut pending.parents;
        let path = self.state.search_path.as_deref().unwrap_or_default();
        match statement {
            Statement::CreateTable(table) if !table.temporary => {
                let links = table
                    .inherits
                    .iter()
                    .flatten()
                    .chain(&table.partition_of)
                    .map(|name| resolve(&pending.presence, path, object_name_identity(name)))
                    .collect();
                let mut name = object_name_identity(&table.name);
                let bare = relation_suffix_key(&name) == name;
                if let Some(schema) = path.first().filter(|_| bare) {
                    name = format!("{}.{name}", relation_part_key(schema));
                }
                let presence = Arc::make_mut(&mut pending.presence);
                let previous = presence.get(&name);
                if table.if_not_exists && previous == Some(&Presence::Present) {
                    return;
                }
                // An explicit path can start with a missing or inaccessible schema.
                let status = if bare {
                    Presence::Possible
                } else {
                    Presence::Present
                };
                let previous = presence.insert(name.clone(), status);
                if !table.if_not_exists || previous == Some(Presence::Absent) {
                    Arc::make_mut(parents).insert(name, links);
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
                            let status = match (table.if_exists, presence.get(&name)) {
                                (true, Some(Presence::Absent)) => continue,
                                (true, None) => Presence::IfPresent(name.clone()),
                                (true, Some(status)) => status.clone(),
                                _ => Presence::Present,
                            };
                            let new =
                                rename(Arc::make_mut(parents), &name, object_name_identity(new));
                            presence.insert(name.clone(), Presence::Absent);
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
                    // Detaching does not undo a type change already propagated
                    // to this partition or any of its descendants.
                    if !attach && affected(parents, &parent, &pending.recursive) {
                        let key = relation_key(&child);
                        Arc::make_mut(&mut pending.direct).insert(key.clone());
                        Arc::make_mut(&mut pending.recursive).insert(key);
                    }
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

type Parents = BTreeMap<String, Vec<String>>;

fn relation_key(name: &str) -> (String, Option<String>) {
    let mut parts = crate::decoded_parts(name).into_iter().rev();
    (parts.next().unwrap_or_default(), parts.next())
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
        if presence.get(&key).is_some_and(|p| *p != Presence::Absent) {
            return key;
        }
    }
    if !path.is_empty() {
        return name;
    }
    // With no explicit path, use only an unambiguous local identity.
    let mut candidates = presence
        .iter()
        .filter_map(|(key, status)| (*status != Presence::Absent).then_some(key))
        .filter(|key| relation_suffix_key(key) == name);
    match (candidates.next(), candidates.next()) {
        (Some(key), None) => key.clone(),
        _ => name,
    }
}

fn rename(parents: &mut Parents, old: &str, new: String) -> String {
    let new = match relation_key(old).1 {
        Some(schema) => format!("{}.{}", relation_part_key(&schema), new),
        None => new,
    };
    if let Some(links) = parents.remove(old) {
        parents.insert(new.clone(), links);
    }
    for link in parents.values_mut().flatten() {
        if link == old {
            link.clone_from(&new);
        }
    }
    new
}
