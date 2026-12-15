use super::binding::binding;
use super::{relation_part_key, relation_suffix_key, CatalogTable, PendingDdl, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::{PendingChange, SqlParentLinks};
use std::collections::{BTreeMap, BTreeSet};

pub(super) enum ColumnType<'a> {
    Source(&'a str),
    Known(bool),
    PossibleBoolean,
    Unknown(Option<&'a str>),
}

pub(super) fn last_change<'a>(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    read_name: &str,
    column: &str,
    pending: &'a PendingDdl,
    defaults: &[String],
    file: &str,
) -> Option<ColumnType<'a>> {
    // A schema-less catalog can return a bare key for a qualified read.
    let bare = relation_suffix_key(read_name) == read_name;
    let mut name = std::borrow::Cow::Borrowed(if bare { table.name.as_str() } else { read_name });
    let mut uncertain = false;
    let mut unknown_column_type = false;
    let mut source = None;
    let mut saved = None;
    let replayed = catalog.replayed_file(file);
    let start = if replayed { pending.committed_len } else { 0 };
    for change in pending.changes[start..].iter().rev() {
        if change
            .column
            .as_deref()
            .is_some_and(|name| name != source.unwrap_or(column))
        {
            continue;
        }
        let owner = binding(catalog, change, defaults);
        // Two bare references on the unchanged implicit path bind alike.
        // A role-dependent SET cannot provide this proof.
        let same_path = bare
            && pending.implicit_path
            && change.schema.is_none()
            && change.path.as_ref().is_some_and(Vec::is_empty);
        let target = matches_relation(catalog, &name, change, owner)
            .map(|known| known || same_path)
            .or_else(|| {
                pending_ancestor(catalog, table, change, change.recursive.as_ref()?, owner)
            });
        let Some(definite) = target else { continue };
        if let Some(rename) = &change.rename {
            if change.column.is_none() {
                if !definite {
                    return Some(ColumnType::Unknown(saved));
                }
                name = match owner {
                    Some(schema) if relation_suffix_key(&rename.source) == rename.source => {
                        format!("{}.{}", relation_part_key(schema), rename.source).into()
                    }
                    _ => rename.source.as_str().into(),
                };
                continue;
            }
            if !definite {
                uncertain = true;
                if table
                    .columns
                    .iter()
                    .any(|c| c.name == source.unwrap_or(column) && c.data_type == "boolean")
                {
                    return Some(ColumnType::PossibleBoolean);
                }
            }
            source = Some(rename.source.as_str());
            if !replayed || rename.committed.get().is_none() {
                saved = source;
            } else if !table
                .columns
                .iter()
                .any(|candidate| candidate.name == column)
            {
                // The replay path and rule path can bind different tables.
                uncertain = true;
                saved = source;
            }
            continue;
        }
        // An ambiguous mutation may have missed this table. Keep looking for
        // an earlier boolean addition or conversion absent from the catalog.
        match (definite, change.boolean) {
            (true, Some(value)) if !uncertain => return Some(ColumnType::Known(value)),
            (_, Some(true)) => return Some(ColumnType::PossibleBoolean),
            // A possible integer write cannot undo a definite integer type.
            // A later unknown column type can, even for an integer catalog entry.
            (true, Some(false)) if !unknown_column_type => return Some(ColumnType::Known(false)),
            (true, Some(false)) => return Some(ColumnType::PossibleBoolean),
            _ => {
                // A guarded add skips an existing column. An intervening
                // DROP still invalidates the earlier type as we walk back.
                unknown_column_type |=
                    !change.guarded_add && change.column.is_some() && change.boolean.is_none();
                uncertain = true;
            }
        }
    }
    if uncertain {
        Some(ColumnType::Unknown(saved))
    } else {
        saved.map(ColumnType::Source)
    }
}

fn matches_relation(
    catalog: &SchemaCatalog,
    name: &str,
    change: &PendingChange,
    owner: Option<&str>,
) -> Option<bool> {
    let parts = no_mistakes_postgres_sql::decoded_parts(name);
    let schema = parts
        .iter()
        .rev()
        .nth(1)
        .map(String::as_str)
        .or(catalog.declared_schema());
    if parts.last() != Some(&change.table) {
        return None;
    }
    match owner.zip(schema) {
        Some((a, b)) => (a == b).then_some(true),
        None => Some(false),
    }
}

fn qualified(catalog: &SchemaCatalog, name: &str) -> String {
    if let Some(schema) = catalog
        .declared_schema()
        .filter(|_| relation_suffix_key(name) == name)
    {
        format!("{}.{name}", relation_part_key(schema))
    } else {
        name.to_owned()
    }
}

/// Merge catalog ancestry only for children without a local CREATE.
/// A detached edge masks just that parent, including in diamond inheritance.
fn pending_ancestor(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    change: &PendingChange,
    links: &BTreeMap<String, SqlParentLinks>,
    owner: Option<&str>,
) -> Option<bool> {
    let mut matched = None;
    let mut work = vec![table];
    let mut visited = BTreeSet::new();
    while let Some(child) = work.pop() {
        let local = links
            .get(&qualified(catalog, &child.name))
            .or_else(|| links.get(&child.name));
        let existing = child
            .partition_of
            .iter()
            .chain(&child.inherited_from)
            .filter(|name| {
                local.is_none_or(|links| {
                    !links.local
                        && !links.edges.contains_key(*name)
                        && !links.edges.contains_key(&qualified(catalog, name))
                })
            });
        let attached = local
            .into_iter()
            .flat_map(|links| &links.edges)
            .filter_map(|(parent, attached)| attached.then_some(parent));
        for name in existing.chain(attached) {
            if !visited.insert(name) {
                continue;
            }
            if let Some(definite) = matches_relation(catalog, name, change, owner) {
                if definite {
                    return Some(true);
                }
                matched = Some(false);
            }
            if let Some(parent) = catalog.bounded_relation(name) {
                work.push(parent);
            }
        }
    }
    matched
}
