use super::RULE_ID;
use anyhow::{bail, Context, Result};
use no_mistakes_postgres_sql::idents::{parse_relation_identity, relation_suffix_key};
use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequiredMatch {
    pub source_table: String,
    pub source_column: String,
    pub table: String,
    pub column: String,
}

impl RequiredMatch {
    pub(super) fn compile(&self) -> Result<Self> {
        let identifier = |field: &str, value: &str, column: bool| {
            parse_relation_identity(value)
                .filter(|key| !relation_suffix_key(key).is_empty())
                .filter(|key| !column || relation_suffix_key(key) == key)
                .with_context(|| {
                    let kind = if column { "column" } else { "relation" };
                    format!("{RULE_ID} option requireMatches.{field}: expected a {kind} identifier, got {value:?}")
                })
        };
        Ok(Self {
            source_table: identifier("sourceTable", &self.source_table, false)?,
            source_column: identifier("sourceColumn", &self.source_column, true)?,
            table: identifier("table", &self.table, false)?,
            column: identifier("column", &self.column, true)?,
        })
    }

    pub(super) fn check(&self) -> String {
        format!(
            "match:{}.{}={}.{}",
            self.source_table, self.source_column, self.table, self.column
        )
    }
}

pub(super) fn compile(entries: Option<&[RequiredMatch]>) -> Result<Vec<RequiredMatch>> {
    if matches!(entries, Some([])) {
        bail!("{RULE_ID} option requireMatches: expected at least one key pair");
    }
    entries
        .unwrap_or_default()
        .iter()
        .map(RequiredMatch::compile)
        .collect()
}
