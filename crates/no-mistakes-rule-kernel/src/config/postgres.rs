use serde::{Deserialize, Serialize};

pub use crate::postgres_unanalyzable_schema::RULE_IDS as POSTGRES_UNANALYZABLE_SCHEMA_RULE_IDS;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeTableDeclaration {
    pub pattern: String,
    pub template: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum BodyPolicy {
    #[default]
    Ignore,
    #[serde(alias = "require-bound")]
    Advise,
    Report,
}

pub const COUNT_BOOLEAN_EXPRESSION: &str = "count-boolean-expression";
pub const UPDATED_AT_SWEEP: &str = "updated-at-sweep";
pub const DISJOINT_TARGET_OR: &str = "disjoint-target-or";
pub const VACUOUS_NOT_NULL_OR: &str = "vacuous-not-null-or";
pub const UPSERT_OVERWRITES_ALL: &str = "upsert-overwrites-all";

pub fn catalog_shapes_configured(shapes: &[String]) -> bool {
    shapes.iter().any(|shape| {
        [
            UPDATED_AT_SWEEP,
            DISJOINT_TARGET_OR,
            VACUOUS_NOT_NULL_OR,
            UPSERT_OVERWRITES_ALL,
        ]
        .iter()
        .any(|name| shape.eq_ignore_ascii_case(name))
    })
}
