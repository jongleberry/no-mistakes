use super::EmbeddedSqlOptions;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SqlIdentifierAssertion {
    pub module: String,
    pub name: String,
    pub allowlist_argument: usize,
}

impl EmbeddedSqlOptions {
    pub fn with_sql_identifier_assertions(mut self, assertions: &[SqlIdentifierAssertion]) -> Self {
        self.sql_identifier_assertions = assertions.to_vec();
        self.sql_identifier_assertions.sort();
        self.sql_identifier_assertions.dedup();
        self
    }
}
