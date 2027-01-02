use super::offline::{
    duplicate_keyed_lookups_offline, json_relation_ids_offline, keep_offline,
    lock_ordering_offline, lock_rewrite_evidence_warning, lock_written_rows_offline, no_warning,
    required_predicates_offline, skip_offline, sql_shape_policy_offline, OfflineOutcome,
};
use crate::config::v2::schema::RuleDef;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum CatalogCoverageRequirement {
    Complete,
    Ordering,
    LocalColumnsUnlessForeignKeys,
    CompleteColumnsAndPartitions,
    SupplementalKeys,
    UsableIndexes,
    CompleteColumns,
    CompletePartitions,
    QuerySchema,
    MigrationObjects,
    LockProofs,
    /// Binds any replay: the rule reports each table it cannot prove.
    Replay,
}

use CatalogCoverageRequirement::{
    Complete, CompleteColumns, CompleteColumnsAndPartitions, CompletePartitions,
    LocalColumnsUnlessForeignKeys, Ordering, QuerySchema, SupplementalKeys, UsableIndexes,
};

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct CatalogRuleSpec {
    pub rule_id: &'static str,
    pub coverage: CatalogCoverageRequirement,
    pub requires_database: bool,
    pub requires_database_indexes: bool,
    pub prepare_offline: fn(&mut RuleDef, &RuleDef) -> OfflineOutcome,
    pub warning_without_catalog: fn(&RuleDef) -> Option<&'static str>,
}

const DEFAULT_SPEC: CatalogRuleSpec = spec("default", Complete);

#[doc(hidden)]
pub const CATALOG_RULE_SPECS: &[CatalogRuleSpec] = &[
    CatalogRuleSpec {
        prepare_offline: lock_written_rows_offline,
        warning_without_catalog: lock_rewrite_evidence_warning,
        ..spec(
            "postgres-lock-written-rows-only",
            CatalogCoverageRequirement::LockProofs,
        )
    },
    spec("postgres-column-check-constraints", Complete),
    spec("postgres-polymorphic-target", Complete),
    spec("postgres-relational-storage", Complete),
    spec("postgres-catalog-counts", Complete),
    spec(
        "postgres-column-requires-trigger",
        CatalogCoverageRequirement::MigrationObjects,
    ),
    db_spec("postgres-conflict-ordering", Ordering, true),
    CatalogRuleSpec {
        prepare_offline: lock_ordering_offline,
        requires_database_indexes: true,
        ..spec("postgres-lock-ordering", Ordering)
    },
    spec("postgres-required-comments", Complete),
    spec(
        "postgres-materialized-view-shape",
        CatalogCoverageRequirement::MigrationObjects,
    ),
    spec("postgres-redundant-index", UsableIndexes),
    spec(
        "postgres-duplicate-function-body",
        CatalogCoverageRequirement::MigrationObjects,
    ),
    spec("postgres-table-shape", Complete),
    spec(
        "postgres-status-with-lifecycle-timestamps",
        CompleteColumnsAndPartitions,
    ),
    spec("postgres-object-naming", Complete),
    spec("postgres-column-naming", LocalColumnsUnlessForeignKeys),
    spec("postgres-finite-text-columns", Complete),
    CatalogRuleSpec {
        prepare_offline: sql_shape_policy_offline,
        ..spec("postgres-sql-shape-policy", QuerySchema)
    },
    spec("postgres-array-columns", Complete),
    spec("postgres-key-column-types", SupplementalKeys),
    CatalogRuleSpec {
        prepare_offline: keep_offline,
        ..spec("postgres-indexed-predicates", QuerySchema)
    },
    spec("postgres-no-transformed-uuid-predicates", QuerySchema),
    CatalogRuleSpec {
        prepare_offline: required_predicates_offline,
        ..spec("postgres-required-predicates", CompletePartitions)
    },
    spec("postgres-explicit-columns", CompleteColumns),
    spec("postgres-generated-column-predicates", Ordering),
    spec("postgres-no-generated-column-writes", Ordering),
    spec("postgres-bounded-statements", QuerySchema),
    CatalogRuleSpec {
        prepare_offline: json_relation_ids_offline,
        ..spec("postgres-json-relation-ids", QuerySchema)
    },
    spec("postgres-grouping-not-aggregation", QuerySchema),
    CatalogRuleSpec {
        prepare_offline: duplicate_keyed_lookups_offline,
        ..spec("postgres-no-duplicate-keyed-lookups", QuerySchema)
    },
    CatalogRuleSpec {
        prepare_offline: keep_offline,
        ..spec(
            "postgres-idempotent-insert",
            CatalogCoverageRequirement::Replay,
        )
    },
];

#[doc(hidden)]
pub fn catalog_rule_spec(rule_id: &str) -> CatalogRuleSpec {
    CATALOG_RULE_SPECS
        .iter()
        .copied()
        .find(|spec| spec.rule_id == rule_id)
        .unwrap_or(DEFAULT_SPEC)
}

pub(super) const fn spec(
    rule_id: &'static str,
    coverage: CatalogCoverageRequirement,
) -> CatalogRuleSpec {
    CatalogRuleSpec {
        rule_id,
        coverage,
        requires_database: false,
        requires_database_indexes: false,
        prepare_offline: skip_offline,
        warning_without_catalog: no_warning,
    }
}

pub(super) const fn db_spec(
    rule_id: &'static str,
    coverage: CatalogCoverageRequirement,
    requires_database_indexes: bool,
) -> CatalogRuleSpec {
    CatalogRuleSpec {
        requires_database: true,
        requires_database_indexes,
        ..spec(rule_id, coverage)
    }
}

#[doc(hidden)]
pub fn uses_migration_objects(rule: &str) -> bool {
    matches!(
        catalog_rule_spec(rule).coverage,
        CatalogCoverageRequirement::MigrationObjects | CatalogCoverageRequirement::LockProofs
    )
}

/// Whether check must prepare migration facts for the rule to bind.
#[doc(hidden)]
pub fn requests_replay(rule: &str) -> bool {
    uses_migration_objects(rule)
        || catalog_rule_spec(rule).coverage == CatalogCoverageRequirement::Replay
}

/// Whether the rule scans migration files directly, so its include filter
/// scopes migration paths. Embedded lock checks select query files with that
/// filter instead; the migration evidence behind them is selected separately.
#[doc(hidden)]
pub fn scans_migrations_directly(rule: &str) -> bool {
    matches!(
        catalog_rule_spec(rule).coverage,
        CatalogCoverageRequirement::MigrationObjects
    )
}
