//! Inspect prepared namespace and value-flow facts for exported SQL fragment escapes.
use anyhow::Result;
use no_mistakes_postgres_engine::TrustedSqlTag;
use serde::Deserialize;

pub mod ambient;
pub mod fact_reads;
pub mod load_gap;
mod load_lex;
pub mod load_windows;
pub mod tags;
pub mod text;

pub const RULE_ID: &str = "postgres-sql-fragment-escape";

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub trusted_sql_tags: Vec<TrustedSqlTag>,
}

impl Options {
    pub fn validate(&self) -> Result<()> {
        for (index, tag) in self.trusted_sql_tags.iter().enumerate() {
            for (field, value) in [("module", &tag.module), ("name", &tag.name)] {
                anyhow::ensure!(
                    !value.trim().is_empty(),
                    "{RULE_ID}: options.trustedSqlTags[{index}].{field} must be nonblank"
                );
            }
        }
        Ok(())
    }
}

pub fn has_trusted_tags(tags: &[TrustedSqlTag]) -> bool {
    tags.iter()
        .any(|tag| !tag.module.is_empty() && !tag.name.is_empty())
}
