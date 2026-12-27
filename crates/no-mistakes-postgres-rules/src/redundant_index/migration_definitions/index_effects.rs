use super::table_parents::TableParents;
use no_mistakes_postgres_sql::types::{
    SqlMigrationDefinition, SqlMigrationIndexEffect as Effect, SqlMigrationIndexOwner,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type LiveDefinitions<'a> = BTreeMap<&'a SqlMigrationDefinition, LiveDefinition<'a>>;

#[derive(Clone)]
pub(super) struct LiveDefinition<'a> {
    pub(super) source_order: Option<usize>,
    pub(super) file: &'a str,
    owner: Option<IndexOwner<'a>>,
}

#[derive(Clone)]
struct IndexOwner<'a> {
    table: &'a [String; 2],
    columns: BTreeSet<&'a str>,
}

impl<'a> LiveDefinition<'a> {
    pub(super) fn new(file: &'a str, owner: Option<&'a SqlMigrationIndexOwner>) -> Self {
        Self {
            file,
            source_order: owner.map(|owner| owner.source_order),
            owner: owner.map(|owner| IndexOwner {
                table: &owner.table,
                columns: owner.columns.iter().map(String::as_str).collect(),
            }),
        }
    }
}

pub(super) fn drop_index(live: &mut LiveDefinitions<'_>, name: &[String], parents: &TableParents) {
    let owner = live
        .iter()
        .find_map(|(definition, entry)| {
            (definition.name == name)
                .then_some(entry.owner.as_ref())
                .flatten()
        })
        .map(|owner| owner.table);
    live.retain(|definition, entry| {
        let Some(index) = &entry.owner else {
            return true;
        };
        definition.name != name
            && !owner.is_some_and(|table| {
                index.table != table && parents.inherits(index.table, table, true) != Some(false)
            })
    });
}

/// A non-cascading drop removes indexes on the table and its partitions; other tables and
/// function signatures keep theirs.
pub(super) fn drop_table_indexes(
    live: &mut LiveDefinitions<'_>,
    table: &[String; 2],
    parents: &TableParents,
) {
    live.retain(|_, entry| {
        entry
            .owner
            .as_ref()
            .is_none_or(|index| parents.inherits(index.table, table, true) == Some(false))
    });
}

/// Forget every identity a change to a possibly temporary `table` could affect.
pub(super) fn forget_table(
    live: &mut LiveDefinitions<'_>,
    table: &[String; 2],
    parents: &TableParents,
) {
    let row_type = quoted_table(table);
    live.retain(|definition, entry| match &entry.owner {
        _ if definition.name == table => false,
        Some(index) => parents.inherits(index.table, table, false) == Some(false),
        None => !uses_row_type(definition, &row_type),
    });
}

fn quoted_table(table: &[String; 2]) -> String {
    format!(
        "\"{}\".\"{}\"",
        table[0].replace('"', "\"\""),
        table[1].replace('"', "\"\"")
    )
}

fn uses_row_type(definition: &SqlMigrationDefinition, row_type: &str) -> bool {
    definition
        .argument_types
        .iter()
        .flatten()
        .any(|argument| argument.strip_suffix("[]").unwrap_or(argument) == row_type)
}

pub(super) fn apply<'a>(
    live: &mut LiveDefinitions<'a>,
    table: &'a [String; 2],
    effect: &'a Effect,
    parents: &mut TableParents,
) {
    let renamed_type = if let Effect::RenameTable(new) = effect {
        let index = SqlMigrationDefinition {
            name: table.to_vec(),
            argument_types: None,
        };
        if live.remove(&index).is_some() {
            return;
        }
        parents.rename(table, new);
        Some(quoted_table(table))
    } else {
        None
    };
    live.retain(|definition, entry| {
        let Some(owner) = &mut entry.owner else {
            return !renamed_type
                .as_ref()
                .is_some_and(|name| uses_row_type(definition, name));
        };
        let same_table = owner.table == table;
        match effect {
            Effect::DropColumns { names, only } => {
                (!same_table
                    && (*only || parents.inherits(owner.table, table, false) == Some(false)))
                    || names
                        .iter()
                        .all(|name| !owner.columns.contains(name.as_str()))
            }
            Effect::InvalidateName(name) => !same_table || definition.name[1] != *name,
            Effect::RenameTable(new) if same_table => {
                entry.source_order = None;
                owner.table = new;
                true
            }
            Effect::RenameColumn { from, to } if owner.columns.contains(from.as_str()) => {
                match parents.inherits(owner.table, table, false) {
                    Some(true) => {
                        // Keep the name for repeated-definition checks, but
                        // the original key and predicate text is now stale.
                        entry.source_order = None;
                        owner.columns.remove(from.as_str());
                        owner.columns.insert(to);
                        true
                    }
                    Some(false) => true,
                    None => false,
                }
            }
            _ => true,
        }
    });
}
