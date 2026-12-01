use no_mistakes_postgres_sql::types::{
    SqlMigrationDefinition, SqlMigrationIndexEffect as Effect, SqlMigrationIndexOwner,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type LiveDefinitions<'a> = BTreeMap<&'a SqlMigrationDefinition, LiveDefinition<'a>>;

pub(super) struct LiveDefinition<'a> {
    pub(super) file: &'a str,
    owner: Option<IndexOwner<'a>>,
}

struct IndexOwner<'a> {
    table: &'a [String; 2],
    columns: BTreeSet<&'a str>,
}

impl<'a> LiveDefinition<'a> {
    pub(super) fn new(file: &'a str, owner: Option<&'a SqlMigrationIndexOwner>) -> Self {
        Self {
            file,
            owner: owner.map(|owner| IndexOwner {
                table: &owner.table,
                columns: owner.columns.iter().map(String::as_str).collect(),
            }),
        }
    }
}

#[derive(Default)]
pub(super) struct TableParents(BTreeMap<[String; 2], BTreeSet<[String; 2]>>);

impl TableParents {
    pub(super) fn update(&mut self, table: &[String; 2], parent: &[String; 2], add: bool) {
        let parents = self.0.entry(table.clone()).or_default();
        if add {
            parents.insert(parent.clone());
        } else {
            parents.remove(parent);
        }
    }

    fn rename(&mut self, old: &[String; 2], new: &[String; 2]) {
        if let Some(parents) = self.0.remove(old) {
            self.0.insert(new.clone(), parents);
        }
        for parents in self.0.values_mut() {
            if parents.remove(old) {
                parents.insert(new.clone());
            }
        }
    }

    fn inherits(&self, table: &[String; 2], target: &[String; 2]) -> bool {
        let mut pending = vec![table];
        let mut visited = BTreeSet::new();
        while let Some(parent) = pending.pop() {
            if parent == target {
                return true;
            }
            if visited.insert(parent) {
                pending.extend(self.0.get(parent).into_iter().flatten());
            }
        }
        false
    }
}

pub(super) fn apply<'a>(
    live: &mut LiveDefinitions<'a>,
    table: &'a [String; 2],
    effect: &'a Effect,
    parents: &mut TableParents,
) {
    let renamed_type = if let Effect::RenameTable(new) = effect {
        parents.rename(table, new);
        Some(format!(
            "\"{}\".\"{}\"",
            table[0].replace('"', "\"\""),
            table[1].replace('"', "\"\"")
        ))
    } else {
        None
    };
    live.retain(|definition, entry| {
        let Some(owner) = &mut entry.owner else {
            return !renamed_type.as_ref().is_some_and(|name| {
                definition
                    .argument_types
                    .iter()
                    .flatten()
                    .any(|argument| argument.strip_suffix("[]").unwrap_or(argument) == name)
            });
        };
        let same_table = owner.table == table;
        match effect {
            Effect::DropColumns { names, only } => {
                (!same_table && (*only || !parents.inherits(owner.table, table)))
                    || names
                        .iter()
                        .all(|name| !owner.columns.contains(name.as_str()))
            }
            Effect::InvalidateName(name) => !same_table || definition.name[1] != *name,
            Effect::RenameTable(new) if same_table => {
                owner.table = new;
                true
            }
            Effect::RenameColumn { from, to } if parents.inherits(owner.table, table) => {
                if owner.columns.remove(from.as_str()) {
                    owner.columns.insert(to);
                }
                true
            }
            _ => true,
        }
    });
}
