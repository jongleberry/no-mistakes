use super::{OpaqueSchemaStatement, SchemaFunction, SchemaFunctionKey, SchemaState};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(super) use super::inventory_index::InventoryGapIndex;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum OpaqueRoutineScope {
    Exact(Vec<(SchemaFunctionKey, bool)>),
    Unresolved(Option<BTreeSet<String>>),
    InventoryDrop {
        order: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        database: Option<String>,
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
            Self::InventoryDrop { order, schemas, .. } => {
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
    /// Whether a routine statement leaves unresolved evidence in the selected schema.
    /// Returns `None` for statements without a dedicated routine scope.
    pub fn opaque_routine_applies(&self, index: usize, schema: Option<&str>) -> Option<bool> {
        self.opaque_routine_applies_in(index, schema, None)
    }

    /// Only a matching connection identity permits narrowing a three-part drop.
    pub fn opaque_routine_applies_in(
        &self,
        index: usize,
        schema: Option<&str>,
        current_database: Option<&str>,
    ) -> Option<bool> {
        self.opaque_routine_statements.get(&index).map(|scope| {
            if let OpaqueRoutineScope::InventoryDrop {
                database: Some(db),
                order,
                ..
            } = scope
            {
                if Some(db.as_str()) != current_database {
                    return schema.is_none_or(|name| *order > self.unscoped_routine_start(name));
                }
            }
            let schema_start = schema.and_then(|schema| self.routine_schema_start.get(schema));
            let inherited = schema
                .and_then(|schema| self.routine_inventory_imports.get(schema))
                .is_some_and(|gaps| gaps.contains(&index));
            inherited || scope.applies(&self.functions, schema, schema_start.copied())
        })
    }

    /// Routine-only drops and comment writes cannot change relation presence.
    pub fn has_relation_opacity(&self) -> bool {
        self.relation_gap_count() > 0
    }

    /// Whether a replay gap can affect relation allowance audits. Label-only changes leave
    /// relation facts intact, even though later replay still treats them conservatively.
    pub fn has_relation_audit_opacity(&self) -> bool {
        self.relation_gap_count() > self.enum_label_only_gaps
    }

    /// Creating an enum can shadow a column type without changing the table inventory.
    pub fn has_table_name_opacity(&self) -> bool {
        self.relation_gap_count() > self.enum_label_only_gaps + self.enum_creation_gaps
    }

    /// Exact routine replacement targets recorded for one opaque statement, or
    /// `None` when the statement has no exact scope: an unbounded or
    /// schema-bounded mutation never resolves through catalog routine evidence.
    pub fn opaque_exact_routine_targets(
        &self,
        index: usize,
    ) -> Option<Vec<(SchemaFunctionKey, bool)>> {
        match self.opaque_routine_statements.get(&index)? {
            OpaqueRoutineScope::Exact(targets) => Some(targets.clone()),
            OpaqueRoutineScope::Unresolved(_) | OpaqueRoutineScope::InventoryDrop { .. } => None,
        }
    }

    pub(super) fn clear_routines_in_schema(&mut self, schema: &str) {
        self.routine_inventory_imports.remove(schema);
        self.routine_import_start.remove(schema);
        let start = SchemaFunctionKey {
            schema: schema.to_owned(),
            name: String::new(),
            argument_types: Vec::new(),
        };
        let keys: Vec<_> = self
            .functions
            .range(start..)
            .take_while(|(key, _)| key.schema == schema)
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            self.functions.remove(&key);
        }
    }

    pub(super) fn record_routine_inventory_drop(
        &mut self,
        scope: Option<(Option<String>, BTreeSet<String>)>,
    ) {
        let (database, schemas) = scope.map_or((None, None), |(db, names)| (db, Some(names)));
        let order = self.last_routine_inventory_drop.unwrap_or_default() + 1;
        self.last_routine_inventory_drop = Some(order);
        let index = self.opaque_statements.len() - 1;
        self.routine_only_gaps += usize::from(self.opaque_statements[index].categories.is_empty());
        self.routine_gap_index
            .insert(order, index, schemas.as_ref());
        self.opaque_routine_statements.insert(
            index,
            OpaqueRoutineScope::InventoryDrop {
                order,
                database,
                schemas,
            },
        );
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
        self.comment_only_gaps = 0;
        self.opaque_statements.retain(|statement| {
            let routine = scopes.next_if(|(index, _)| *index == old_index);
            old_index += 1;
            if let Some((previous_index, scope)) = routine {
                if let OpaqueRoutineScope::InventoryDrop { order, schemas, .. } = &scope {
                    self.routine_gap_index
                        .insert(*order, new_index, schemas.as_ref());
                    if new_index != previous_index {
                        moved_inventory_gaps.insert(previous_index, new_index);
                    }
                }
                self.opaque_routine_statements.insert(new_index, scope);
            } else if !keep(statement) {
                return false;
            }
            self.comment_only_gaps += usize::from(statement.comments_only());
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
