use no_mistakes_postgres_sql::types::{
    SqlMigrationDefinition, SqlMigrationIndexEffect as Effect, SqlMigrationIndexOwner,
};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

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

type ParentMap = BTreeMap<[String; 2], BTreeMap<[String; 2], bool>>;

#[derive(Clone, Default)]
pub(super) struct TableParents(Rc<ParentMap>);

impl TableParents {
    pub(super) fn update(
        &mut self,
        table: &[String; 2],
        parent: &[String; 2],
        add: bool,
        partition: bool,
    ) {
        let parents = Rc::make_mut(&mut self.0).entry(table.clone()).or_default();
        if add {
            parents.insert(parent.clone(), partition);
        } else {
            parents.remove(parent);
        }
    }

    pub(super) fn drop_table(&mut self, table: &[String; 2]) {
        let removed: BTreeSet<_> = self
            .0
            .keys()
            .filter(|child| self.inherits(child, table, true))
            .cloned()
            .collect();
        Rc::make_mut(&mut self.0).retain(|child, parents| {
            parents.retain(|parent, _| parent != table && !removed.contains(parent));
            !removed.contains(child)
        });
    }

    fn rename(&mut self, old: &[String; 2], new: &[String; 2]) {
        let tables = Rc::make_mut(&mut self.0);
        if let Some(parents) = tables.remove(old) {
            tables.insert(new.clone(), parents);
        }
        for parents in tables.values_mut() {
            if let Some(partition) = parents.remove(old) {
                parents.insert(new.clone(), partition);
            }
        }
    }

    fn inherits(&self, table: &[String; 2], target: &[String; 2], partitions_only: bool) -> bool {
        let mut pending = vec![table];
        let mut visited = BTreeSet::new();
        while let Some(parent) = pending.pop() {
            if parent == target {
                return true;
            }
            if visited.insert(parent) {
                pending.extend(self.0.get(parent).into_iter().flatten().filter_map(
                    |(ancestor, partition)| (!partitions_only || *partition).then_some(ancestor),
                ));
            }
        }
        false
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
                index.table != table && parents.inherits(index.table, table, true)
            })
    });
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
                (!same_table && (*only || !parents.inherits(owner.table, table, false)))
                    || names
                        .iter()
                        .all(|name| !owner.columns.contains(name.as_str()))
            }
            Effect::InvalidateName(name) => !same_table || definition.name[1] != *name,
            Effect::RenameTable(new) if same_table => {
                owner.table = new;
                true
            }
            Effect::RenameColumn { from, to } if parents.inherits(owner.table, table, false) => {
                if owner.columns.remove(from.as_str()) {
                    owner.columns.insert(to);
                }
                true
            }
            _ => true,
        }
    });
}
