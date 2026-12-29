use serde::{Deserialize, Serialize};

pub use crate::postgres_unanalyzable_schema::RULE_IDS as POSTGRES_UNANALYZABLE_SCHEMA_RULE_IDS;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeTableDeclaration {
    pub pattern: String,
    pub template: String,
}
