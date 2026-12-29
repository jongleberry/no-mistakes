use serde::{Deserialize, Serialize};

/// Rules that consume migration facts from the lenient SQL parser. Catalog
/// snapshot rules load JSONC and cannot contain a synthetic SQL marker.
pub const POSTGRES_UNANALYZABLE_SCHEMA_RULE_IDS: &[&str] = &[
    "postgres-constraint-validate",
    "postgres-fk-index",
    "postgres-generated-column-predicates",
    "postgres-idempotent-insert",
    "postgres-identifier-length",
    "postgres-no-add-column",
    "postgres-no-generated-column-writes",
    "postgres-redundant-index",
    "postgres-require-fk-on-delete",
    "postgres-require-named-constraints",
    "postgres-sql-statement-policy",
];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeTableDeclaration {
    pub pattern: String,
    pub template: String,
}
