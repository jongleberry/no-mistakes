//! Static PostgreSQL schema state replayed from shared migration schema facts.
use crate::types::SqlSchemaFileFacts;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
mod accessors;
mod auxiliary;
pub(crate) mod call_arguments;
mod enum_declarations;
mod events;
pub(crate) mod extract;
mod inventory_index;
mod model;
mod namespace_index;
mod objects;
pub(crate) mod oid_literals;
mod pg_type;
mod possible_kinds;
mod queries;
pub(crate) mod regclass;
mod removals;
mod replay;
#[doc(hidden)]
pub use model::OverloadDeclaration;
mod routine_gaps;
mod type_identity;
mod view_moves;
mod view_sources;
use routine_gaps::OpaqueRoutineScope;
type CompetingIndexes = BTreeMap<(String, String), Vec<Vec<String>>>;
type DomainKey = (String, String);
pub use auxiliary::*;
pub use enum_declarations::{enum_declarations, SqlEnumDeclaration, SqlEnumDeclarations};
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
    CategoryCoverage, ComparisonOperand, ComparisonOverload, OpaqueSchemaStatement,
    RelationCoverage, SchemaCoverageCategory, SchemaGeneratedKind, SchemaIdentityKind,
    SchemaProvenance, SchemaRelationKind, VarcharBinding,
};
pub use objects::{
    ColumnTypeUncertainty, PartitionParent, PossibleTypeSchemas, SchemaCheckConstraint,
    SchemaColumn, SchemaForeignKey, SchemaIndex, SchemaIndexKey, SchemaPrimaryKey, SchemaRelation,
    SchemaSequence, SchemaUniqueConstraint,
};
#[doc(hidden)]
pub use pg_type::{
    canonical_pg_type_name, catalog_column_display, catalog_name_for_display_type,
    format_function_type, is_builtin_format_type, is_catalog_builtin_type_name,
    may_name_generated_array,
};
pub use removals::RemovedConstraint;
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
    /// First replay step of the current statement, shared by all ALTER actions.
    #[serde(skip)]
    type_lookup_step: Option<usize>,
    /// Slash-normalized migration paths in the exact `sort_sql_files` order replayed.
    pub migration_order: Vec<String>,
    /// Proven no-ops keyed by file, statement and ADD COLUMN ordinal.
    #[serde(skip)]
    pub skipped_additions: BTreeMap<String, BTreeSet<(Vec<usize>, usize)>>,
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
    /// Foreign keys and checks that a statement on their own table removed.
    #[serde(skip)]
    pub removed_constraints: Vec<RemovedConstraint>,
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
    pub(crate) domain_storage: BTreeMap<DomainKey, String>,
    #[serde(skip)]
    pub(crate) domain_base_candidates: BTreeMap<DomainKey, BTreeSet<DomainKey>>,
    #[serde(skip)]
    pub(crate) uncertain_domains: BTreeSet<(String, String)>,
    /// Exact type names removed at a known point in the replay's opacity history.
    #[serde(skip)]
    pub(crate) dropped_type_names: BTreeMap<DomainKey, usize>,
    /// Schema type inventories that started empty and have no later replay gaps.
    #[serde(skip)]
    pub(crate) fresh_type_schemas: BTreeMap<String, BTreeSet<String>>,
    /// Opaque statements encountered during replay, in replay order.
    pub opaque_statements: Vec<OpaqueSchemaStatement>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    opaque_routine_statements: BTreeMap<usize, OpaqueRoutineScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_routine_inventory_drop: Option<usize>,
    #[serde(default, skip_serializing_if = "is_zero")]
    routine_only_gaps: usize,
    #[serde(skip)]
    comment_only_gaps: usize,
    #[serde(skip)]
    comment_schema_start: BTreeMap<String, usize>,
    /// Unreplayed COMMENT targets by stored name and possible schema, with last replay step.
    #[serde(skip)]
    comment_targets: BTreeMap<String, BTreeMap<String, model::CommentTarget>>,
    #[serde(default, skip_serializing_if = "is_zero")]
    enum_label_only_gaps: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    enum_creation_gaps: usize,
    #[serde(skip)]
    routine_gap_index: routine_gaps::InventoryGapIndex,
    /// For each proven new schema, the last routine drop before it was created.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    routine_schema_start: BTreeMap<String, usize>,
    /// Earliest source cutoff for moves when a database qualifier cannot narrow the schema.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    routine_import_start: BTreeMap<String, usize>,
    /// Opaque statement indexes that may affect routines moved into each schema.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    routine_inventory_imports: BTreeMap<String, BTreeSet<usize>>,
    #[doc(hidden)]
    #[serde(default)]
    pub next_index_order: usize,
    #[serde(skip)]
    pub(crate) has_unmodeled_temp_tables: bool,
    #[serde(skip)]
    pub(crate) unmodeled_temp_names: BTreeMap<String, bool>,
    #[serde(skip)]
    pub(crate) possibly_removed_tables: BTreeSet<(String, String)>,
    #[serde(skip)]
    pub(crate) possible_tables: BTreeMap<(String, String), BTreeSet<(String, String)>>,
    #[serde(skip)]
    possible_creation_kinds: BTreeMap<(String, String), Vec<SchemaRelationKind>>,
    #[serde(skip)]
    possible_moved_indexes: BTreeMap<(String, String), view_moves::PossibleMovedIndexes>,
    #[serde(skip)]
    possible_view_renames: BTreeMap<(String, String), view_moves::PossibleViewRename>,
    #[serde(skip)]
    pub(crate) namespace_index: namespace_index::SchemaNamespaceIndex,
    #[serde(skip)]
    competing_sequence_indexes: BTreeMap<(String, String), CompetingIndexes>,
    #[serde(skip)]
    uncertain_sequence_names: BTreeSet<(String, String)>,
}

impl SchemaState {
    /// The column binding is already schema-qualified at its declaration site.
    pub fn domain_storage_type(&self, domain: &str) -> Option<&str> {
        let [schema, name]: [String; 2] = crate::decoded_parts(domain).try_into().ok()?;
        let key = (schema, name);
        self.domains.get(&key).filter(|known| **known)?;
        self.domain_storage.get(&key).map(String::as_str)
    }
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}
