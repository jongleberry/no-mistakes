use super::{SchemaFunction, SchemaFunctionKey};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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
                    && schema
                        .zip(schemas.as_ref())
                        .is_none_or(|(name, scopes)| scopes.contains(name))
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
