mod sentences;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SqlResidualReason {
    OpaqueSqlTail,
    UnresolvedSqlFragment,
    InvalidSql,
    SqlVariantsTruncated,
    MissingPreparedSqlFacts,
    UnknownSchemaTable,
    UnknownEnabledSubcheck,
    UnresolvedReplaySafety,
    MissingRelationCatalog,
    UnknownRelation,
    UnknownRelationOwner,
    MissingPartitionKeyCatalog,
    ExpressionPartitionKey,
    UnprovenPlanScenario,
    UnresolvedLockingSelect,
    UnknownLockedRelation,
    UnresolvedColumnOwner,
    AmbiguousColumnOwner,
    OuterJoinResidualFilter,
    UnobservedExpressionIndexState,
    UnobservedRuntimeIndexInventory,
    UnknownRelationOrWriteWidth,
    UnknownRowWildcard,
    UnknownRelationWidth,
    UnresolvedConflictStatement,
    UnresolvedConflictCatalogOrSource,
    UnresolvedLeadingSql,
    InvalidComposedSql,
    NonliteralSqlHelperArgument,
    RustSourceNotAnalyzed,
    UnclassifiedView,
    UnverifiedViewColumns,
}

impl SqlResidualReason {
    pub const ALL: &'static [Self] = &[
        Self::OpaqueSqlTail,
        Self::UnresolvedSqlFragment,
        Self::InvalidSql,
        Self::SqlVariantsTruncated,
        Self::MissingPreparedSqlFacts,
        Self::UnknownSchemaTable,
        Self::UnknownEnabledSubcheck,
        Self::UnresolvedReplaySafety,
        Self::MissingRelationCatalog,
        Self::UnknownRelation,
        Self::UnknownRelationOwner,
        Self::MissingPartitionKeyCatalog,
        Self::ExpressionPartitionKey,
        Self::UnprovenPlanScenario,
        Self::UnresolvedLockingSelect,
        Self::UnknownLockedRelation,
        Self::UnresolvedColumnOwner,
        Self::AmbiguousColumnOwner,
        Self::OuterJoinResidualFilter,
        Self::UnobservedExpressionIndexState,
        Self::UnobservedRuntimeIndexInventory,
        Self::UnknownRelationOrWriteWidth,
        Self::UnknownRowWildcard,
        Self::UnknownRelationWidth,
        Self::UnresolvedConflictStatement,
        Self::UnresolvedConflictCatalogOrSource,
        Self::UnresolvedLeadingSql,
        Self::InvalidComposedSql,
        Self::NonliteralSqlHelperArgument,
        Self::RustSourceNotAnalyzed,
        Self::UnclassifiedView,
        Self::UnverifiedViewColumns,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::OpaqueSqlTail => "opaque-sql-tail",
            Self::UnresolvedSqlFragment => "unresolved-sql-fragment",
            Self::InvalidSql => "invalid-sql",
            Self::SqlVariantsTruncated => "sql-variants-truncated",
            Self::MissingPreparedSqlFacts => "missing-prepared-sql-facts",
            Self::UnknownSchemaTable => "unknown-schema-table",
            Self::UnknownEnabledSubcheck => "unknown-enabled-subcheck",
            Self::UnresolvedReplaySafety => "unresolved-replay-safety",
            Self::MissingRelationCatalog => "missing-relation-catalog",
            Self::UnknownRelation => "unknown-relation",
            Self::UnknownRelationOwner => "unknown-relation-owner",
            Self::MissingPartitionKeyCatalog => "missing-partition-key-catalog",
            Self::ExpressionPartitionKey => "expression-partition-key",
            Self::UnprovenPlanScenario => "unproven-plan-scenario",
            Self::UnresolvedLockingSelect => "unresolved-locking-select",
            Self::UnknownLockedRelation => "unknown-locked-relation",
            Self::UnresolvedColumnOwner => "unresolved-column-owner",
            Self::AmbiguousColumnOwner => "ambiguous-column-owner",
            Self::OuterJoinResidualFilter => "outer-join-residual-filter",
            Self::UnobservedExpressionIndexState => "unobserved-expression-index-state",
            Self::UnobservedRuntimeIndexInventory => "unobserved-runtime-index-inventory",
            Self::UnknownRelationOrWriteWidth => "unknown-relation-or-write-width",
            Self::UnknownRowWildcard => "unknown-row-wildcard",
            Self::UnknownRelationWidth => "unknown-relation-width",
            Self::UnresolvedConflictStatement => "unresolved-conflict-statement",
            Self::UnresolvedConflictCatalogOrSource => "unresolved-conflict-catalog-or-source",
            Self::UnresolvedLeadingSql => "unresolved-leading-sql",
            Self::InvalidComposedSql => "invalid-composed-sql",
            Self::NonliteralSqlHelperArgument => "nonliteral-sql-helper-argument",
            Self::RustSourceNotAnalyzed => "rust-source-not-analyzed",
            Self::UnclassifiedView => "Cannot classify the view as plain or materialized",
            Self::UnverifiedViewColumns => {
                "Cannot verify unqualified column ownership or ID aliases for the view"
            }
        }
    }

    pub const fn explanation(self) -> &'static str {
        sentences::explanation(self)
    }

    pub fn parse_code(code: &str) -> Option<Self> {
        match code {
            "opaque-sql-tail" => Some(Self::OpaqueSqlTail),
            "unresolved-sql-fragment" => Some(Self::UnresolvedSqlFragment),
            "invalid-sql" => Some(Self::InvalidSql),
            "sql-variants-truncated" => Some(Self::SqlVariantsTruncated),
            "missing-prepared-sql-facts" => Some(Self::MissingPreparedSqlFacts),
            "unknown-schema-table" => Some(Self::UnknownSchemaTable),
            "unknown-enabled-subcheck" => Some(Self::UnknownEnabledSubcheck),
            "unresolved-replay-safety" => Some(Self::UnresolvedReplaySafety),
            "missing-relation-catalog" => Some(Self::MissingRelationCatalog),
            "unknown-relation" => Some(Self::UnknownRelation),
            "unknown-relation-owner" => Some(Self::UnknownRelationOwner),
            "missing-partition-key-catalog" => Some(Self::MissingPartitionKeyCatalog),
            "expression-partition-key" => Some(Self::ExpressionPartitionKey),
            "unproven-plan-scenario" => Some(Self::UnprovenPlanScenario),
            "unresolved-locking-select" => Some(Self::UnresolvedLockingSelect),
            "unknown-locked-relation" => Some(Self::UnknownLockedRelation),
            "unresolved-column-owner" => Some(Self::UnresolvedColumnOwner),
            "ambiguous-column-owner" => Some(Self::AmbiguousColumnOwner),
            "outer-join-residual-filter" => Some(Self::OuterJoinResidualFilter),
            "unobserved-expression-index-state" => Some(Self::UnobservedExpressionIndexState),
            "unobserved-runtime-index-inventory" => Some(Self::UnobservedRuntimeIndexInventory),
            "unknown-relation-or-write-width" => Some(Self::UnknownRelationOrWriteWidth),
            "unknown-row-wildcard" => Some(Self::UnknownRowWildcard),
            "unknown-relation-width" => Some(Self::UnknownRelationWidth),
            "unresolved-conflict-statement" => Some(Self::UnresolvedConflictStatement),
            "unresolved-conflict-catalog-or-source" => {
                Some(Self::UnresolvedConflictCatalogOrSource)
            }
            "unresolved-leading-sql" => Some(Self::UnresolvedLeadingSql),
            "invalid-composed-sql" => Some(Self::InvalidComposedSql),
            "nonliteral-sql-helper-argument" => Some(Self::NonliteralSqlHelperArgument),
            "rust-source-not-analyzed" => Some(Self::RustSourceNotAnalyzed),
            "Cannot classify the view as plain or materialized" => Some(Self::UnclassifiedView),
            "Cannot verify unqualified column ownership or ID aliases for the view" => {
                Some(Self::UnverifiedViewColumns)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
