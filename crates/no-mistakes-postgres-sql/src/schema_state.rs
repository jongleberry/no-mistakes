//! Static PostgreSQL schema state replayed from shared migration schema facts.
use crate::types::SqlSchemaFileFacts;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod auxiliary;
pub(crate) mod call_arguments;
mod events;
pub(crate) mod extract;
mod model;
mod objects;
pub(crate) mod oid_literals;
mod pg_type;
pub(crate) mod regclass;
mod replay;
mod routine_gaps;
mod type_identity;
use routine_gaps::OpaqueRoutineScope;

pub use auxiliary::*;
pub use events::auxiliary::*;
pub use events::{
    CatalogGuardBinding, ConstraintGuard, OpaqueTablePresence, SqlQualifiedName,
    SqlSchemaAttachIndex, SqlSchemaColumnDef, SqlSchemaConstraintDef, SqlSchemaCreateIndex,
    SqlSchemaCreateTable, SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaForeignServerChange,
    SqlSchemaIndexKeyDef,
    SqlSchemaRenameIndex, SqlSchemaTableMutation,
};
pub use model::{
    CategoryCoverage, OpaqueSchemaStatement, RelationCoverage, SchemaCoverageCategory,
    SchemaGeneratedKind, SchemaIdentityKind, SchemaProvenance, SchemaRelationKind,
};
pub use objects::{
    PartitionParent, SchemaCheckConstraint, SchemaColumn, SchemaForeignKey, SchemaIndex,
    SchemaIndexKey, SchemaPrimaryKey, SchemaRelation, SchemaSequence, SchemaUniqueConstraint,
};
#[doc(hidden)]
pub use pg_type::{format_function_type, is_catalog_builtin_type_name};
#[doc(hidden)]
pub use type_identity::{object_type_identity, object_type_identity_parts};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ForeignServerUncertainty {
    TentativeCreation,
    PossibleRemoval,
    ExistingBinding,
}

/// Replayed PostgreSQL schema state across ordered migration files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaState {
    /// Slash-normalized migration paths in the exact `cmp_sql_rel` order replayed.
    pub migration_order: Vec<String>,
    /// Final search path after replay.
    pub search_path: Vec<String>,
    /// Live persistent relations keyed by `(schema, name)`.
    pub relations: BTreeMap<(String, String), SchemaRelation>,
    #[serde(skip)]
    foreign_servers: BTreeMap<String, String>,
    #[serde(skip)]
    uncertain_foreign_servers: BTreeMap<String, ForeignServerUncertainty>,
    #[serde(skip)]
    possible_foreign_wrappers: BTreeMap<String, BTreeSet<String>>,
    #[serde(skip)]
    attachment_coverage: Option<replay::AttachmentCoverage>,
    /// Persistent tables proven removed, with their last drop location.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dropped_tables: BTreeMap<(String, String), SchemaProvenance>,
    /// Live persistent sequences keyed by `(schema, name)`.
    pub sequences: BTreeMap<(String, String), SchemaSequence>,
    #[serde(default)]
    pub functions: BTreeMap<SchemaFunctionKey, SchemaFunction>,
    #[serde(default)]
    pub enums: BTreeMap<(String, String), SchemaEnum>,
    /// Opaque statements encountered during replay, in replay order.
    pub opaque_statements: Vec<OpaqueSchemaStatement>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    opaque_routine_statements: BTreeMap<usize, OpaqueRoutineScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_routine_inventory_drop: Option<usize>,
    #[serde(default, skip_serializing_if = "is_zero")]
    routine_only_gaps: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    enum_label_only_gaps: usize,
    #[serde(skip)]
    routine_gap_index: routine_gaps::InventoryGapIndex,
    /// For each proven new schema, the last routine drop before it was created.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    routine_schema_start: BTreeMap<String, usize>,
    /// Opaque statement indexes that may affect routines moved into each schema.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    routine_inventory_imports: BTreeMap<String, BTreeSet<usize>>,
    #[doc(hidden)]
    #[serde(default)]
    pub next_index_order: usize,
    #[serde(skip)]
    pub(crate) has_unmodeled_temp_tables: bool,
    #[serde(skip)]
    pub(crate) unmodeled_temp_names: BTreeSet<String>,
    #[serde(skip)]
    pub(crate) possibly_removed_tables: BTreeSet<(String, String)>,
    #[serde(skip)]
    pub(crate) possible_tables: BTreeMap<(String, String), BTreeSet<(String, String)>>,
    #[serde(skip)]
    possible_creation_kinds: BTreeMap<(String, String), Option<SchemaRelationKind>>,
    #[serde(skip)]
    possible_moved_indexes: BTreeMap<(String, String), PossibleMovedIndexes>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct PossibleMovedIndexes {
    names: BTreeSet<String>,
    incomplete: bool,
}

impl SchemaState {
    /// Kind established by all recorded creations at a possibly present relation name.
    pub fn possible_creation_kind(&self, key: &(String, String)) -> Option<SchemaRelationKind> {
        self.possible_tables
            .contains_key(key)
            .then(|| self.possible_creation_kinds.get(key).copied().flatten())
            .flatten()
    }

    fn record_possible_creation_kind(&mut self, key: (String, String), kind: SchemaRelationKind) {
        self.possible_creation_kinds
            .entry(key)
            .and_modify(|existing| {
                if *existing != Some(kind) {
                    *existing = None;
                }
            })
            .or_insert(Some(kind));
    }

    /// Whether a routine statement leaves unresolved evidence in the selected schema.
    /// Returns `None` for statements without a dedicated routine scope.
    pub fn opaque_routine_applies(&self, index: usize, schema: Option<&str>) -> Option<bool> {
        self.opaque_routine_statements.get(&index).map(|scope| {
            let schema_start = schema.and_then(|schema| self.routine_schema_start.get(schema));
            let inherited = schema
                .and_then(|schema| self.routine_inventory_imports.get(schema))
                .is_some_and(|gaps| gaps.contains(&index));
            inherited || scope.applies(&self.functions, schema, schema_start.copied())
        })
    }

    /// Whether replay has an opaque statement other than a routine-only inventory drop.
    pub fn has_relation_opacity(&self) -> bool {
        self.opaque_statements.len() > self.routine_only_gaps
    }

    /// Whether a replay gap can affect relation allowance audits. Label-only changes leave
    /// relation facts intact, even though later replay still treats them conservatively.
    pub fn has_relation_audit_opacity(&self) -> bool {
        self.opaque_statements.len() > self.routine_only_gaps + self.enum_label_only_gaps
    }

    fn clear_routines_in_schema(&mut self, schema: &str) {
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

    fn allocate_index_order(&mut self) -> usize {
        let order = self.next_index_order;
        self.next_index_order += 1;
        order
    }

    /// Parents whose ordinary scans may include a child with uncertain presence or edges.
    pub fn possible_inheritance_parents(&self) -> impl Iterator<Item = &(String, String)> {
        self.possible_tables.values().flatten().chain(
            self.relations
                .values()
                .filter(|relation| !relation.coverage.partitions.is_proven())
                .flat_map(|relation| relation.inherited_from.iter().chain(&relation.partition_of)),
        )
    }

    fn rename_possible_parent(&mut self, old: &(String, String), new: &(String, String)) {
        if self.possibly_removed_tables.remove(old) {
            self.possibly_removed_tables.insert(new.clone());
        }
        if let Some(parents) = self.possible_tables.remove(old) {
            self.possible_tables
                .entry(new.clone())
                .or_default()
                .extend(parents);
        }
        for parents in self.possible_tables.values_mut() {
            if parents.remove(old) {
                parents.insert(new.clone());
            }
        }
    }

    /// Replay migration files ordered by `cmp_sql_rel` on their slash-normalized `path`.
    pub fn from_migration_files(files: &[&SqlSchemaFileFacts]) -> Self {
        let owned: Vec<(String, &SqlSchemaFileFacts)> = files
            .iter()
            .map(|facts| {
                (
                    no_mistakes_invocation::RepoPath::slash_os_display(&facts.path),
                    *facts,
                )
            })
            .collect();
        let pairs: Vec<(&str, &SqlSchemaFileFacts)> = owned
            .iter()
            .map(|(path, facts)| (path.as_str(), *facts))
            .collect();
        Self::from_named_files(&pairs)
    }

    /// Replay migration files using explicit slash-normalized relative paths.
    pub fn from_named_files(files: &[(&str, &SqlSchemaFileFacts)]) -> Self {
        replay::replay_files(files)
    }

    /// Look up a relation by exact `(schema, name)`.
    pub fn relation(&self, schema: &str, name: &str) -> Option<&SchemaRelation> {
        self.relations.get(&(schema.to_string(), name.to_string()))
    }

    /// Look up per-category coverage for a relation.
    pub fn coverage(
        &self,
        schema: &str,
        name: &str,
        category: SchemaCoverageCategory,
    ) -> Option<&CategoryCoverage> {
        self.relation(schema, name)
            .map(|rel| rel.coverage.category(category))
    }

    /// Whether any live relation partitions or inherits from `(schema, name)`.
    pub fn has_descendants(&self, schema: &str, name: &str) -> bool {
        let target = (schema.to_string(), name.to_string());
        self.relations.values().any(|rel| {
            rel.partition_of.as_ref() == Some(&target) || rel.inherited_from.contains(&target)
        })
    }
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}
