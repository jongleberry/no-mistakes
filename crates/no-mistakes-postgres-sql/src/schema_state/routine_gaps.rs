use super::{OpaqueSchemaStatement, SchemaFunction, SchemaFunctionKey, SchemaState};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct InventoryGapIndex {
    pub(super) global: Vec<usize>,
    pub(super) by_schema: BTreeMap<String, Vec<usize>>,
}

impl InventoryGapIndex {
    fn insert(&mut self, index: usize, schemas: Option<&BTreeSet<String>>) {
        if let Some(schemas) = schemas {
            for schema in schemas {
                self.by_schema
                    .entry(schema.clone())
                    .or_default()
                    .push(index);
            }
        } else {
            self.global.push(index);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum OpaqueRoutineScope {
    Exact(Vec<(SchemaFunctionKey, bool)>),
    Unresolved(Option<BTreeSet<String>>),
    InventoryDrop {
        order: usize,
        schemas: Option<BTreeSet<String>>,
    },
}

impl OpaqueRoutineScope {
    pub(super) fn applies(
        &self,
        functions: &BTreeMap<SchemaFunctionKey, SchemaFunction>,
        schema: Option<&str>,
        schema_start: Option<usize>,
    ) -> bool {
        match self {
            Self::Exact(targets) => targets.iter().any(|(key, existed)| {
                schema.is_none_or(|schema| schema == key.schema)
                    && functions
                        .get(key)
                        .map_or(!existed, |function| !function.has_proven_definition())
            }),
            Self::Unresolved(owners) => schema
                .zip(owners.as_ref())
                .is_none_or(|(schema, owners)| owners.contains(schema)),
            Self::InventoryDrop { order, schemas } => {
                schema_start.is_none_or(|start| *order > start)
                    && schema.zip(schemas.as_ref()).is_none_or(|(name, scopes)| {
                        scopes.contains(crate::idents::stored_identifier(name))
                    })
            }
        }
    }

    pub(super) fn propagate_move(&mut self, source: &SchemaFunctionKey, dest: &SchemaFunctionKey) {
        if let Self::Exact(targets) = self {
            if targets.iter().any(|(key, _)| key == source)
                && !targets.iter().any(|(key, _)| key == dest)
            {
                targets.push((dest.clone(), true));
            }
        }
    }
}

impl SchemaState {
    pub(super) fn record_routine_inventory_drop(&mut self, schemas: Option<BTreeSet<String>>) {
        let order = self.last_routine_inventory_drop.unwrap_or_default() + 1;
        self.last_routine_inventory_drop = Some(order);
        let index = self.opaque_statements.len() - 1;
        self.routine_only_gaps += usize::from(self.opaque_statements[index].categories.is_empty());
        self.routine_gap_index.insert(index, schemas.as_ref());
        self.opaque_routine_statements
            .insert(index, OpaqueRoutineScope::InventoryDrop { order, schemas });
    }

    pub(super) fn retain_opaque_statements(
        &mut self,
        mut keep: impl FnMut(&OpaqueSchemaStatement) -> bool,
    ) {
        let mut scopes = std::mem::take(&mut self.opaque_routine_statements)
            .into_iter()
            .peekable();
        self.routine_gap_index = InventoryGapIndex::default();
        let mut moved_inventory_gaps = BTreeMap::new();
        let mut old_index = 0;
        let mut new_index = 0;
        self.opaque_statements.retain(|statement| {
            let routine = scopes.next_if(|(index, _)| *index == old_index);
            old_index += 1;
            if let Some((previous_index, scope)) = routine {
                if let OpaqueRoutineScope::InventoryDrop { schemas, .. } = &scope {
                    self.routine_gap_index.insert(new_index, schemas.as_ref());
                    if new_index != previous_index {
                        moved_inventory_gaps.insert(previous_index, new_index);
                    }
                }
                self.opaque_routine_statements.insert(new_index, scope);
            } else if !keep(statement) {
                return false;
            }
            new_index += 1;
            true
        });
        if !moved_inventory_gaps.is_empty() {
            for gaps in self.routine_inventory_imports.values_mut() {
                *gaps = gaps
                    .iter()
                    .map(|index| moved_inventory_gaps.get(index).copied().unwrap_or(*index))
                    .collect();
            }
        }
    }
}
