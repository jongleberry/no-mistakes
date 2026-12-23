use anyhow::Result;
use no_mistakes_ts_analysis::source_access::SourceAccess;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod arbiter;
mod bounded;
mod build;
mod builtin_relations;
pub mod checks;
mod column;
mod count_owners;
mod discriminant;
mod enum_types;
mod enums;
mod expressions;
mod fallback;
mod findings;
mod from_state;
mod function;
mod function_body;
mod function_cardinality;
mod function_clauses;
mod function_comment;
mod function_escape;
mod function_outputs;
mod function_quote;
mod load;
pub use load::UnsupportedSavedCatalog;
mod locations;
#[cfg(test)]
mod logical_scope_tests;
mod migration_shape;
mod model;
mod names;
mod nesting;
mod partition;
mod paths;
mod projection_cache;
mod relation_identity;
mod relation_identity_replay;
mod resolve;
mod row_security;
mod runtime_tables;
pub use runtime_tables::{is_placeholder_relation, RuntimeTableDeclaration, RuntimeTablePatterns};
mod scalar_functions;
mod search_path;
mod skipped;
pub use skipped::SkippedCatalogObjects;
mod snapshot;
pub mod supplement;
mod table_scope;
mod test_json;
#[cfg(test)]
mod tests;
mod trigger;
mod trigger_body_kinds;
mod trigger_column_writes;
pub use trigger_column_writes::TriggerColumnWrite;
#[cfg(test)]
mod trigger_column_writes_tests;
#[cfg(test)]
mod trigger_column_writes_unanalyzable_tests;
mod trigger_functions;
mod trigger_new_use;
mod trigger_writes;
mod view_columns;
mod view_definition;
mod view_relation;

use arbiter::ArbiterTable;
pub use arbiter::{CanonicalIndex, CanonicalOrderKey, ResolvedArbiter};
pub use bounded::{canonical_bound_expr, BoundedUniqueIndex};
pub use builtin_relations::BuiltinRelation;
pub use count_owners::{CatalogCountOwnerAnalysis, CatalogCountOwners};
pub use expressions::{
    expression_matches, normalize_expression, order_prefix_matches, parse_postgres_expression,
};
pub use findings::{
    canonical_key, catalog_finding, mark_used, require_catalog_path, AllowEntry, AllowList,
    CatalogObjectRef, MissingCatalogPath,
};
pub use model::{
    CatalogCheck, CatalogColumn, CatalogCoverage, CatalogEnum, CatalogForeignKey, CatalogFunction,
    CatalogIndexInfo, CatalogIndexKey, CatalogTable, CatalogTrigger, CatalogUnique, CatalogView,
    GeneratedKind, PartitionKey, PartitionKeyElement, PartitionStrategy, RelationKind,
    TriggerEvent, TriggerTiming,
};
pub(crate) use names::plain_column;
pub use names::{decoded_parts, normalize_identifier};
use paths::catalog_path;
pub use paths::normalize_catalog_path;
pub use row_security::{CatalogPolicyDetails, CatalogRowSecurity, PolicyCommand};
use snapshot::Snapshot;
pub use trigger_body_kinds::CatalogTriggerBodyKind;
pub use trigger_writes::{CatalogTriggerWrite, CatalogTriggerWrites};
pub use view_columns::CatalogViewColumn;
#[derive(Debug, Clone, Default)]
pub struct SchemaCatalog {
    coverage: CatalogCoverage,
    relation_coverage: CatalogCoverage,
    table_names_proven: bool,
    column_allowances_proven: bool,
    schema: Option<String>,
    search_path_evidence: BTreeMap<String, Option<BTreeSet<String>>>,
    current_database: Option<String>,
    tables: BTreeMap<String, ArbiterTable>,
    model_tables: BTreeMap<String, CatalogTable>,
    unknown_columns: BTreeSet<String>,
    runtime_tables: runtime_tables::RuntimeTableShapes,
    row_security: BTreeMap<String, CatalogRowSecurity>,
    descendant_presence: BTreeMap<String, bool>,
    inheritance_parents: BTreeSet<String>,
    relation_fallback: std::sync::OnceLock<fallback::RelationFallback>,
    functions: BTreeMap<String, CatalogFunction>,
    trigger_function_identities: BTreeMap<String, BTreeMap<String, String>>,
    projections:
        std::sync::Arc<std::sync::OnceLock<std::sync::Arc<projection_cache::ProjectionCache>>>,
    enums: BTreeMap<String, CatalogEnum>,
    views: BTreeMap<String, CatalogView>,
    uncertain_view_presence: BTreeSet<CatalogObjectRef>,
    view_fallback: std::sync::OnceLock<fallback::RelationFallback>,
    locations: locations::CatalogLocations,
    skipped: SkippedCatalogObjects,
    unobserved_index_tables: BTreeMap<String, Vec<String>>,
}
impl SchemaCatalog {
    pub fn coverage(&self) -> CatalogCoverage {
        self.coverage
    }

    /// Completeness of the relation inventory used to resolve bare column owners.
    pub fn relation_coverage(&self) -> CatalogCoverage {
        self.relation_coverage
    }

    pub fn skipped(&self) -> &SkippedCatalogObjects {
        &self.skipped
    }

    /// Exact connected database name, when explicitly supplied by the catalog producer.
    pub fn current_database(&self) -> Option<&str> {
        self.current_database.as_deref()
    }

    /// Schema named by the catalog snapshot, when the producer set one.
    pub fn declared_schema(&self) -> Option<&str> {
        self.schema.as_deref()
    }

    pub fn load(root: &Path, raw_path: &str, sources: &dyn SourceAccess) -> Result<Self> {
        let (path, snapshot, locations) = load::read_snapshot(root, raw_path, sources)?;
        let mut catalog = Self::from_snapshot(&path.display().to_string(), snapshot)?;
        catalog.locations = locations;
        Ok(catalog)
    }

    pub fn from_json_value(path: &str, value: serde_json::Value) -> Result<Self> {
        let snapshot = load::parse_snapshot(path, value, false)?;
        Self::from_snapshot(path, snapshot)
    }

    fn from_snapshot(path: &str, snapshot: Snapshot) -> Result<Self> {
        build::from_snapshot(path, snapshot)
    }

    /// Adapt a static `SchemaState` replayed from migrations into a `SchemaCatalog`.
    pub fn from_schema_state(
        state: &no_mistakes_postgres_sql::SchemaState,
        schema: Option<&str>,
    ) -> Result<Self> {
        from_state::from_schema_state(state, schema)
    }

    pub fn tables(&self) -> impl Iterator<Item = &CatalogTable> {
        self.model_tables
            .values()
            .filter(|table| !self.is_proof_only_table(&table.name))
    }

    pub fn functions(&self) -> impl Iterator<Item = &CatalogFunction> {
        self.functions.values()
    }

    pub fn enums(&self) -> impl Iterator<Item = &CatalogEnum> {
        self.enums.values()
    }

    pub fn views(&self) -> impl Iterator<Item = &CatalogView> {
        self.views.values()
    }
}
