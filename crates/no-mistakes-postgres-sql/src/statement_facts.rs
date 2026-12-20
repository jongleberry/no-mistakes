mod bounds;
mod plan_query;
pub use plan_query::{PlanStatementKey, SqlPlanQuery};
mod debug;
mod grouping;
mod insert;
mod isolation;
mod iteration;
mod json_writes;
mod keyed_lookups;
mod locations;
mod parse_failures;
mod select;
mod transformed;
mod triggers;
mod writes;
pub use bounds::{
    SqlBareRead, SqlBareTable, SqlBoundFact, SqlBoundInputMode, SqlBoundItem, SqlBoundItemKind,
    SqlBoundKind, SqlBoundOutput, SqlBoundPin, SqlBoundQuery, SqlGroupKey, SqlPinSource,
    SqlPossibleTemporary, SqlQualifiedRead, SqlQualifiedScope, SqlScalarReads,
};
#[doc(hidden)]
pub use grouping::SqlGroupingQuery;
pub use insert::SqlInsertFact;
#[doc(hidden)]
pub use isolation::{SqlIsolation, SqlIsolationChanges, SqlIsolationEffect};
pub use iteration::{
    SqlConjunctFact, SqlCursorBound, SqlLimitFact, SqlLimitValue, SqlRangeSweepFact, SqlSweepFact,
};
pub use json_writes::SqlJsonWriteFact;
pub use keyed_lookups::{
    SqlAliasedViewPeer, SqlBareViewRowScope, SqlNaturalJoinPeers, SqlQualifiedViewKey,
    SqlSchemaQualifiedViewRead, SqlUsingViewRowRead,
};
pub use keyed_lookups::{
    SqlBareViewRowRead, SqlDuplicateKeyedLookupFact, SqlViewKeyCondition, SqlViewKeyDependencies,
    SqlViewUseFact, SqlViewValuesSortRead, SqlViewValuesWidth,
};
#[doc(hidden)]
pub use locations::SqlLocationDemand;
pub use locations::{SqlFactPosition, SqlFactSite, SqlVariantLocations};
pub use select::{
    SqlCatalogPredicate, SqlColumnClause, SqlColumnUseFact, SqlCountExistenceFact,
    SqlExistsSetOpFact, SqlInnerScopePredicateFact, SqlNullColumn, SqlRelationPredicateFact,
    SqlSelectFact, SqlStarColumnAliasedRelation, SqlStarProjectionFact, SqlStarScopeLevel,
    SqlStarTargetKind,
};
use std::path::PathBuf;
pub use transformed::{
    SqlTransformedColumnClause, SqlTransformedColumnProbeFact, SqlTransformedColumnUseFact,
};
pub use triggers::{SqlTriggerEvent, SqlTriggerFact, SqlTriggerPeriod};
pub use writes::{SqlWriteColumns, SqlWriteFact};
mod query_shapes;
#[doc(hidden)]
pub use query_shapes::{
    ColumnAction, PendingChange, PendingDdl, PendingRename, SqlParentEdge, SqlParentLinks,
    SqlQueryShape, SqlQueryShapeFact, SqlRelationPresence,
};
mod lifecycle;
pub use lifecycle::SqlLifecycleFacts;
#[doc(hidden)]
pub use lifecycle::{SqlBoundSourceLines, SqlFunctionBounds};
#[doc(hidden)]
pub use lifecycle::{SqlLifecycleBatch, SqlLifecycleStep, SqlViewReads};
/// Statement facts for one SQL source (file or embedded call).
#[derive(Clone, PartialEq, Eq, Default)]
pub struct SqlStatementFileFacts {
    #[doc(hidden)]
    pub lock_inventory: Vec<super::lock_inventory::InventoryLockFact>,
    #[doc(hidden)]
    pub lock_routine_wrappers:
        std::collections::BTreeMap<(usize, usize), Vec<super::SqlFunctionCallFact>>,
    #[doc(hidden)]
    pub lock_inventory_unanalyzed: Vec<(usize, usize)>,
    #[doc(hidden)]
    pub lock_inventory_unmatched_advisories: Vec<(usize, usize)>,
    #[doc(hidden)]
    pub lock_isolation: SqlIsolationChanges,
    #[doc(hidden)]
    pub lock_writes: super::statements::lock_writes::LockWriteFacts,
    #[doc(hidden)]
    pub lookup_step: Option<super::statements::lock_writes::lookup::LookupStep>,
    /// Request-local provenance for complete embedded alternatives; absent for legacy sources.
    #[doc(hidden)]
    pub variant_locations: Option<SqlVariantLocations>,
    pub path: PathBuf,
    /// Statement categories shared with schema policy, including static routine DDL.
    pub statement_kinds: Vec<super::types::SqlStatementKind>,
    #[doc(hidden)]
    pub plan_queries: Vec<SqlPlanQuery>,
    pub setting_uses: Vec<super::types::SqlSettingUse>,
    #[doc(hidden)]
    pub clause_uses: Vec<super::SqlPolicyClauseUse>,
    pub function_calls: Vec<super::SqlFunctionCallFact>,
    /// Syntactic write targets; catalog resolution happens after preparation.
    pub writes: Vec<SqlWriteFact>,
    pub json_writes: Vec<SqlJsonWriteFact>,
    pub duplicate_keyed_lookups: Vec<SqlDuplicateKeyedLookupFact>,
    pub view_uses: Vec<SqlViewUseFact>,
    #[doc(hidden)]
    pub grouping_queries: Vec<SqlGroupingQuery>,
    pub inserts: Vec<SqlInsertFact>,
    pub selects: Vec<SqlSelectFact>,
    #[doc(hidden)]
    pub index_probes: std::collections::BTreeMap<(usize, usize), Vec<String>>,
    /// One entry per `UPDATE`. Each entry is that statement's relation instances.
    pub updates: Vec<Vec<SqlRelationPredicateFact>>,
    /// One entry per `DELETE`. Each entry is that statement's relation instances.
    pub deletes: Vec<Vec<SqlRelationPredicateFact>>,
    pub triggers: Vec<SqlTriggerFact>,
    /// `RETURNING *` / `RETURNING t.*` on INSERT, UPDATE, and DELETE.
    pub returning_stars: Vec<SqlStarProjectionFact>,
    /// Bare column comparisons on UPDATE/DELETE WHERE and JOIN ON predicates.
    pub mutation_column_uses: Vec<SqlColumnUseFact>,
    /// Cast and function inputs in WHERE, JOIN ON and HAVING predicates.
    pub transformed_column_uses: Vec<SqlTransformedColumnUseFact>,
    /// Executed OFFSET occurrences in source order.
    pub offset_uses: Vec<super::offset::SqlOffsetFact>,
    /// Row-count bounds of each executed SELECT, UPDATE and DELETE.
    pub bounds: Vec<SqlBoundFact>,
    /// Present only when a lifecycle decision needs per-catalog evidence.
    #[doc(hidden)]
    pub lifecycle: Option<SqlLifecycleFacts>,
    /// Every `LIMIT` / `FETCH FIRST` in the executed statements, in source order.
    pub limit_uses: Vec<SqlLimitFact>,
    /// Limited single-table queries ordered by plain columns: pages of a key walk.
    pub sweeps: Vec<SqlSweepFact>,
    /// Limited or cursor-driven queries range-comparing or ordering by table columns.
    #[doc(hidden)]
    pub range_sweeps: Vec<SqlRangeSweepFact>,
    #[doc(hidden)]
    pub query_shapes: Vec<SqlQueryShapeFact>,
    pub parse_failed: bool,
    /// Recovery found no complete source statement after a parse error.
    pub no_complete_statements: bool,
    /// Source-ordered failed statement starts from the existing recovery pass.
    pub parse_failures: Vec<super::types::SqlUnanalyzableStatement>,
    pub insert_keyword_count: usize,
    pub has_top_level_not_exists: bool,
    pub origin_line: usize,
}
/// `ON CONFLICT` action recovered from an INSERT.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlOnConflictFact {
    pub action: SqlOnConflictAction,
    pub arbiter: SqlConflictArbiter,
    pub assignments: Vec<SqlAssignmentFact>,
    pub where_proof: SqlConflictWhereProof,
    #[doc(hidden)]
    pub copies_conflict_keys_only: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlOnConflictAction {
    DoNothing,
    DoUpdate,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlConflictArbiter {
    Columns(Vec<String>),
    /// Source expression dependencies; `unknown` means membership cannot be proven.
    Expressions {
        columns: Vec<String>,
        /// Columns that participate in one expression and must move together.
        groups: Vec<Vec<String>>,
        unknown: bool,
    },
    Constraint(String),
    Unknown,
}

/// One SET/VALUES assignment classified without keeping the sqlparser AST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlAssignmentFact {
    pub column: String,
    pub form: SqlValueForm,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlValueForm {
    Literal,
    Null,
    Excluded { column: String },
    SelfRef { column: String },
    Coalesce { args: Vec<SqlValueForm> },
    Greatest { args: Vec<SqlValueForm> },
    Least { args: Vec<SqlValueForm> },
    Placeholder,
    Volatile { name: String },
    Subquery,
    Other,
}

/// Conjunctive no-op proofs on `ON CONFLICT … WHERE`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SqlConflictWhereProof {
    pub distinct_from_excluded: Vec<String>,
    pub null_and_excluded_not_null: Vec<String>,
    pub disjunctive: bool,
}
