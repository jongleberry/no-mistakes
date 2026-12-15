use super::RULE_ID;
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::PostgresSchemaOptions;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub sql_include: Vec<String>,
    #[serde(default)]
    pub sql_include_locked: bool,
    pub max_bytes: i64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            sql_include: Vec::new(),
            sql_include_locked: false,
            max_bytes: default_max_bytes(),
        }
    }
}

fn default_max_bytes() -> i64 {
    63
}

pub struct CompiledOptions {
    pub schema: PostgresSchemaOptions,
    pub max_bytes: usize,
}

pub fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    if !(1..=63).contains(&opts.max_bytes) {
        bail!("{RULE_ID} option maxBytes: must be from 1 through 63");
    }
    Ok(CompiledOptions {
        schema: PostgresSchemaOptions {
            sql_include: no_mistakes_postgres_sql::sql_include_policy::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
        max_bytes: opts.max_bytes as usize,
    })
}

#[cfg(test)]
mod tests;
