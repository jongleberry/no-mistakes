use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum SqlQueryComplexity {
    Materialized,
    Lateral,
    Union,
    Distinct,
    RecursiveCte,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlComplexQuery {
    pub line: usize,
    pub kinds: BTreeSet<SqlQueryComplexity>,
    pub plan_scenario: Option<String>,
}
