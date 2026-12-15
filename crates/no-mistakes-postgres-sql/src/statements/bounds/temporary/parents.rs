//! A later INHERIT or ATTACH cannot make earlier DDL recursive retroactively.
use super::TemporaryRelations;
use crate::idents::{object_name_identity, relation_part_key, relation_suffix_key};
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
            self.state.pending_ddl.presence.get(&key) == Some(&true)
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
                    let name = resolve(&pending.parents, path, name);
                    Arc::make_mut(&mut pending.parents).remove(&name);
                    Arc::make_mut(&mut pending.presence).insert(name, false);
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
                    .map(|name| resolve(parents, path, object_name_identity(name)))
                    .collect();
                let mut name = object_name_identity(&table.name);
                if let Some(schema) = path.first().filter(|_| relation_suffix_key(&name) == name) {
                    name = format!("{}.{name}", relation_part_key(schema));
                }
                let previous = Arc::make_mut(&mut pending.presence).insert(name.clone(), true);
                if !table.if_not_exists || previous == Some(false) {
                    Arc::make_mut(parents).insert(name, links);
                }
            }
            Statement::AlterTable(table) if !temporary => {
                let name = object_name_identity(&table.name);
                let name = resolve(parents, path, name);
                for op in &table.operations {
                    let (child, parent, attach) = match op {
                        Op::RenameTable { table_name } => {
                            use sqlparser::ast::RenameTableNameKind::{As, To};
                            let (To(new) | As(new)) = table_name;
                            let new =
                                rename(Arc::make_mut(parents), &name, object_name_identity(new));
                            let presence = Arc::make_mut(&mut pending.presence);
                            presence.insert(name.clone(), false);
                            presence.insert(new, true);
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
                    let child = resolve(parents, path, child);
                    let parent = resolve(parents, path, parent);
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

fn affected(
    parents: &Parents,
    parent: &str,
    changes: &std::collections::BTreeSet<(String, Option<String>)>,
) -> bool {
    if changes.is_empty() {
        return false;
    }
    let mut work = vec![parent];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(name) = work.pop() {
        if !seen.insert(name) {
            continue;
        }
        let (table, schema) = relation_key(name);
        if changes.iter().any(|(target, owner)| {
            target == &table
                && owner
                    .as_ref()
                    .zip(schema.as_ref())
                    .is_none_or(|(a, b)| a == b)
        }) {
            return true;
        }
        work.extend(parents.get(name).into_iter().flatten().map(String::as_str));
    }
    false
}

fn resolve(parents: &Parents, path: &[String], name: String) -> String {
    if relation_suffix_key(&name) != name {
        return name;
    }
    for schema in path {
        let key = format!("{}.{name}", relation_part_key(schema));
        if parents.contains_key(&key) {
            return key;
        }
    }
    if !path.is_empty() {
        return name;
    }
    // With no explicit path, use only an unambiguous local identity.
    let mut candidates = parents
        .keys()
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
