use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

type Table = [String; 2];

#[derive(Clone, Default)]
struct DirectParents {
    unknown: bool,
    relations: BTreeMap<Table, bool>,
}

#[derive(Clone, Default)]
pub(super) struct TableParents {
    unknown: bool,
    tables: Rc<BTreeMap<Table, DirectParents>>,
}

impl TableParents {
    pub(super) fn unknown() -> Self {
        Self {
            unknown: true,
            ..Self::default()
        }
    }

    pub(super) fn created(&mut self, table: &Table) {
        if self.unknown {
            Rc::make_mut(&mut self.tables).insert(table.clone(), DirectParents::default());
        }
    }

    pub(super) fn update(&mut self, table: &Table, parent: &Table, add: bool, partition: bool) {
        let parents = Rc::make_mut(&mut self.tables)
            .entry(table.clone())
            .or_insert_with(|| DirectParents {
                unknown: self.unknown,
                ..DirectParents::default()
            });
        if add {
            parents.relations.insert(parent.clone(), partition);
        } else {
            parents.relations.remove(parent);
        }
    }

    /// The table's direct parents are uncertain, e.g. when its name may be temporary.
    pub(super) fn mark_unknown(&mut self, table: &Table) {
        Rc::make_mut(&mut self.tables)
            .entry(table.clone())
            .or_default()
            .unknown = true;
    }

    pub(super) fn drop_table(&mut self, table: &Table) {
        let removed: BTreeSet<_> = self
            .tables
            .keys()
            .filter(|child| self.inherits(child, table, true) == Some(true))
            .cloned()
            .collect();
        Rc::make_mut(&mut self.tables).retain(|child, parents| {
            parents
                .relations
                .retain(|parent, _| parent != table && !removed.contains(parent));
            !removed.contains(child)
        });
    }

    pub(super) fn rename(&mut self, old: &Table, new: &Table) {
        let tables = Rc::make_mut(&mut self.tables);
        if let Some(parents) = tables.remove(old) {
            tables.insert(new.clone(), parents);
        }
        for parents in tables.values_mut() {
            if let Some(partition) = parents.relations.remove(old) {
                parents.relations.insert(new.clone(), partition);
            }
        }
    }

    pub(super) fn inherits(
        &self,
        table: &Table,
        target: &Table,
        partitions_only: bool,
    ) -> Option<bool> {
        let mut pending = vec![table];
        let mut visited = BTreeSet::new();
        let mut unknown = false;
        while let Some(parent) = pending.pop() {
            if parent == target {
                return Some(true);
            }
            if visited.insert(parent) {
                if let Some(parents) = self.tables.get(parent) {
                    unknown |= parents.unknown;
                    pending.extend(
                        parents
                            .relations
                            .iter()
                            .filter_map(|(ancestor, partition)| {
                                (!partitions_only || *partition).then_some(ancestor)
                            }),
                    );
                } else {
                    unknown |= self.unknown;
                }
            }
        }
        (!unknown).then_some(false)
    }
}
