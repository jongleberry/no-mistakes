//! What a statement removed from the table that it names. A constraint that is only missing
//! has no record here: replay may never have applied it, or another object took it along.
use super::{SchemaIndex, SchemaProvenance, SchemaState};

type RelationKey = (String, String);

/// A foreign key or check, and the statement on its own table that removed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedConstraint {
    pub table: RelationKey,
    pub name: String,
    /// The columns of a foreign key; empty for a check.
    pub columns: Vec<String>,
    pub validated: bool,
    pub declared: SchemaProvenance,
    pub removed: SchemaProvenance,
}

/// The constraints and indexes of a table before a statement that removes some of them.
pub(super) struct Before {
    table: RelationKey,
    at: SchemaProvenance,
    constraints: Vec<RemovedConstraint>,
    indexes: Vec<SchemaIndex>,
}

impl Before {
    pub(super) fn of(state: &SchemaState, table: &RelationKey, at: &SchemaProvenance) -> Self {
        let relation = &state.relations[table];
        let entry = |name: &String, columns: &[String], validated, declared: &SchemaProvenance| {
            RemovedConstraint {
                table: table.clone(),
                name: name.clone(),
                columns: columns.to_vec(),
                validated,
                declared: declared.clone(),
                removed: at.clone(),
            }
        };
        let keys = relation
            .foreign_keys
            .values()
            .filter(|key| key.partition_of.is_none())
            .map(|key| entry(&key.name, &key.columns, key.validated, &key.provenance));
        let checks = relation
            .check_constraints
            .values()
            .filter(|check| check.local)
            .map(|check| entry(&check.name, &[], check.validated, &check.provenance));
        Self {
            table: table.clone(),
            at: at.clone(),
            constraints: keys.chain(checks).collect(),
            indexes: relation.indexes.values().cloned().collect(),
        }
    }

    pub(super) fn record(self, state: &mut SchemaState) {
        let mut constraints = self.constraints;
        if let Some(relation) = state.relations.get_mut(&self.table) {
            constraints.retain(|gone| {
                !relation.foreign_keys.contains_key(&gone.name)
                    && !relation.check_constraints.contains_key(&gone.name)
            });
            for index in self.indexes {
                if !relation.indexes.contains_key(&index.name) {
                    relation.removed_indexes.push((index, self.at.clone()));
                }
            }
        }
        state.removed_constraints.extend(constraints);
    }
}
