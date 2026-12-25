macro_rules! define_reasons {
    ( $( $variant:ident => ($code:literal, $sentence:literal $(,)?), )* ) => {
        #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
        #[repr(usize)]
        pub enum SqlResidualReason {
            $( $variant, )*
        }

        impl SqlResidualReason {
            pub const ALL: &'static [Self] = &[ $( Self::$variant, )* ];
            const CODES: &'static [&'static str] = &[ $( $code, )* ];
            const SENTENCES: &'static [&'static str] = &[ $( $sentence, )* ];

            pub const fn code(self) -> &'static str {
                Self::CODES[self as usize]
            }

            pub const fn explanation(self) -> &'static str {
                Self::SENTENCES[self as usize]
            }

            pub fn parse_code(code: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|reason| reason.code() == code)
            }
        }
    };
}

define_reasons! {
    OpaqueSqlTail => (
        "opaque-sql-tail",
        "executed SQL is not statically recoverable; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
    ),
    UnresolvedSqlFragment => (
        "unresolved-sql-fragment",
        "an appended or interpolated SQL fragment is not statically recoverable; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
    ),
    InvalidSql => (
        "invalid-sql",
        "executed SQL could not be parsed; rewrite it as parseable SQL, or set unanalyzableSql: ignore",
    ),
    SqlVariantsTruncated => (
        "sql-variants-truncated",
        "SQL combinations exceeded the per-site exploration limit, so unexplored branches were not checked; simplify the conditional SQL assembly to fewer branches, or set unanalyzableSql: ignore",
    ),
    MissingPreparedSqlFacts => (
        "missing-prepared-sql-facts",
        "prepared SQL facts were not available for this statement; pass a static SQL literal or trusted tagged template, or set unanalyzableSql: ignore",
    ),
    UnknownSchemaTable => (
        "unknown-schema-table",
        "the target table is missing from the schema catalog or migration files; add its definition to schemaCatalogPath or postgresCatalog.sqlInclude, or set unanalyzableSql: ignore",
    ),
    UnknownEnabledSubcheck => (
        "unknown-enabled-subcheck",
        "an enabled replay-safety check could not be matched to this statement; review the rule configuration or set unanalyzableSql: ignore",
    ),
    UnresolvedReplaySafety => (
        "unresolved-replay-safety",
        "replay safety could not be proven statically from the statement and available schema facts; simplify the INSERT/ON CONFLICT expression or add any missing table and trigger definitions to schemaCatalogPath or postgresCatalog.sqlInclude, or set unanalyzableSql: ignore",
    ),
    MissingRelationCatalog => (
        "missing-relation-catalog",
        "no schema catalog was supplied to verify relation columns or keys; set schemaCatalogPath or postgresCatalog.sqlInclude, or set unanalyzableSql: ignore",
    ),
    UnknownRelation => (
        "unknown-relation",
        "a referenced table or view is missing from the schema catalog; add it to schemaCatalogPath or postgresCatalog.sqlInclude, or set unanalyzableSql: ignore",
    ),
    UnknownRelationOwner => (
        "unknown-relation-owner",
        "the owning table of a referenced column could not be determined; qualify the column with its table or alias, or provide the full schema catalog",
    ),
    MissingPartitionKeyCatalog => (
        "missing-partition-key-catalog",
        "a partitioned table is missing its partition key definition in the schema catalog; supply a complete schemaCatalogPath, or set unanalyzableSql: ignore",
    ),
    ExpressionPartitionKey => (
        "expression-partition-key",
        "a partitioned table uses an expression partition key that cannot be verified statically; verify partition pruning explicitly or set unanalyzableSql: ignore",
    ),
    UnprovenPlanScenario => (
        "unproven-plan-scenario",
        "the query plan evidence does not cover this SQL shape; supply matching saved plan scenarios or update the manifest, or set unanalyzableSql: ignore",
    ),
    UnresolvedLockingSelect => (
        "unresolved-locking-select",
        "a locking SELECT could not be analyzed completely; write the FOR UPDATE SELECT with an explicit relation and ORDER BY, use SKIP LOCKED, or set unanalyzableSql: ignore",
    ),
    UnknownLockedRelation => (
        "unknown-locked-relation",
        "a locked relation is missing from the schema catalog or uses an interpolated name; write the relation name literally and add it to schemaCatalogPath, or set unanalyzableSql: ignore",
    ),
    UnresolvedColumnOwner => (
        "unresolved-column-owner",
        "the owning table or type of a column could not be determined; qualify the column with its table or alias and provide its schema in schemaCatalogPath",
    ),
    AmbiguousColumnOwner => (
        "ambiguous-column-owner",
        "an unqualified column matches more than one table in scope; qualify the column with its table or alias",
    ),
    OuterJoinResidualFilter => (
        "outer-join-residual-filter",
        "a UUID predicate inside an outer-join filter could not be proven indexable; rewrite the predicate against the bare UUID column or verify the join plan, or set unanalyzableSql: ignore",
    ),
    UnobservedExpressionIndexState => (
        "unobserved-expression-index-state",
        "a matching expression index has unknown validity, readiness, or liveness in the catalog; supply a live schema catalog snapshot showing the index state",
    ),
    UnobservedRuntimeIndexInventory => (
        "unobserved-runtime-index-inventory",
        "a table's runtime index inventory is missing from the schema catalog; supply a complete schemaCatalogPath snapshot including indexes",
    ),
    UnknownRelationOrWriteWidth => (
        "unknown-relation-or-write-width",
        "the target table's column order or write width is unknown; name the target columns explicitly in the INSERT or supply the table in schemaCatalogPath",
    ),
    UnknownRowWildcard => (
        "unknown-row-wildcard",
        "a row wildcard expands an expression whose columns cannot be determined statically; expand a known relation or list explicit columns",
    ),
    UnknownRelationWidth => (
        "unknown-relation-width",
        "a wildcard selects from a relation whose column count depends on the PostgreSQL version or is unknown; list the columns the caller uses",
    ),
    UnresolvedConflictStatement => (
        "unresolved-conflict-statement",
        "an INSERT ... ON CONFLICT statement could not be extracted for ordering checks; keep the statement statically parseable so canonical ordering can be checked",
    ),
    UnresolvedConflictCatalogOrSource => (
        "unresolved-conflict-catalog-or-source",
        "the conflict arbiter or source row order could not be resolved from the schema catalog; supply the table's unique constraints in schemaCatalogPath and make the source ORDER BY explicit",
    ),
    UnresolvedLeadingSql => (
        "unresolved-leading-sql",
        "the leading SQL text is not statically visible, so a /* name */ annotation cannot be verified; start the query with a literal /* name */ comment",
    ),
    InvalidComposedSql => (
        "invalid-composed-sql",
        "composed SQL variants could not be parsed; validate and simplify the generated SQL so every branch parses cleanly",
    ),
    NonliteralSqlHelperArgument => (
        "nonliteral-sql-helper-argument",
        "a SQL helper received a non-literal argument, so the leading /* name */ annotation cannot be verified; pass a literal SQL string or template starting with /* name */",
    ),
    RustSourceNotAnalyzed => (
        "rust-source-not-analyzed",
        "this selected Rust SQLx file could not be analyzed because its SQL facts were not prepared or its source did not parse; fix the syntax error or check the SQLx configuration",
    ),
    UnclassifiedView => (
        "Cannot classify the view as plain or materialized",
        "cannot classify the view as plain or materialized; add it to schemaCatalogPath or the explicit views lists",
    ),
    UnverifiedViewColumns => (
        "Cannot verify unqualified column ownership or ID aliases for the view",
        "cannot verify unqualified column ownership or ID aliases for the view; qualify the column references or provide the view definition in schemaCatalogPath",
    ),
}

#[cfg(test)]
mod tests;
