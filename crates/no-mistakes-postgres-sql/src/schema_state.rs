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
mod possible_kinds;
mod queries;
pub(crate) mod regclass;
mod replay;
mod routine_gaps;
mod type_identity;
mod view_moves;
mod view_sources;
use routine_gaps::OpaqueRoutineScope;

type DomainKey = (String, String);

pub use auxiliary::*;
pub use events::auxiliary::*;
pub use events::{
    CatalogGuardBinding, ConstraintGuard, OpaqueTablePresence, SqlQualifiedName,
    SqlSchemaAttachIndex, SqlSchemaColumnDef, SqlSchemaConstraintDef, SqlSchemaCreateIndex,
    SqlSchemaCreateTable, SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaForeignServerChange,
    SqlSchemaIndexKeyDef, SqlSchemaRenameIndex, SqlSchemaTableMutation,
};
#[doc(hidden)]
pub use extract::{view_query_evidence, ViewQueryEvidence};
pub use model::{
    CategoryCoverage, OpaqueSchemaStatement, RelationCoverage, SchemaCoverageCategory,
    SchemaGeneratedKind, SchemaIdentityKind, SchemaProvenance, SchemaRelationKind,
};
pub use objects::{
    ColumnTypeUncertainty, PartitionParent, PossibleTypeSchemas, SchemaCheckConstraint,
    SchemaColumn, SchemaForeignKey, SchemaIndex, SchemaIndexKey, SchemaPrimaryKey, SchemaRelation,
    SchemaSequence, SchemaUniqueConstraint,
};
#[doc(hidden)]
pub use pg_type::{
    catalog_name_for_display_type, format_function_type, is_catalog_builtin_type_name,
    may_name_generated_array,
};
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
    #[serde(skip)]
    pub(crate) search_path_explicit: bool,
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
    /// Domains keyed by schema and name, with whether replay resolved their base type.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub domains: BTreeMap<(String, String), bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) domain_bases: BTreeMap<DomainKey, DomainKey>,
    #[serde(skip)]
    pub(crate) domain_base_candidates: BTreeMap<DomainKey, BTreeSet<DomainKey>>,
    #[serde(skip)]
    pub(crate) uncertain_domains: BTreeSet<(String, String)>,
    /// Exact type names removed at a known point in the replay's opacity history.
    #[serde(skip)]
    pub(crate) dropped_type_names: BTreeMap<DomainKey, usize>,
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
    possible_creation_kinds: BTreeMap<(String, String), Vec<SchemaRelationKind>>,
    #[serde(skip)]
    possible_moved_indexes: BTreeMap<(String, String), PossibleMovedIndexes>,
    #[serde(skip)]
    uncertain_sequence_names: BTreeSet<(String, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct PossibleMovedIndexes {
    names: BTreeSet<String>,
    incomplete: bool,
    cleared: BTreeSet<String>,
}

impl SchemaState {
    fn allocate_index_order(&mut self) -> usize {
        let order = self.next_index_order;
        self.next_index_order += 1;
        order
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
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}
