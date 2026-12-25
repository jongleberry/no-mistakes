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

impl SqlQueryComplexity {
    pub fn name(self) -> &'static str {
        match self {
            Self::Materialized => "materialized",
            Self::Lateral => "lateral",
            Self::Union => "union",
            Self::Distinct => "distinct",
            Self::RecursiveCte => "recursive-cte",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlComplexQuery {
    pub line: usize,
    pub kinds: BTreeSet<SqlQueryComplexity>,
    pub plan_scenario: Option<String>,
    pub statement_hash: String,
}
