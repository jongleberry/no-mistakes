use super::{Options as EvalOptions, DEFAULT_ALLOW_DIRECTIVE};
use no_mistakes_postgres_engine::PostgresSchemaOptions;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub sql_include: Vec<String>,
    #[serde(default)]
    pub sql_include_locked: bool,
    pub allow_directive: String,
    pub allowed_columns: Vec<String>,
    pub allowed_tables: Vec<String>,
}

pub struct CompiledOptions {
    pub schema: PostgresSchemaOptions,
    pub eval: EvalOptions,
}

pub fn compile_options(opts: &Options) -> CompiledOptions {
    CompiledOptions {
        schema: PostgresSchemaOptions {
            sql_include: no_mistakes_postgres_sql::sql_include_policy::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
        eval: EvalOptions {
            allow_directive: if opts.allow_directive.is_empty() {
                DEFAULT_ALLOW_DIRECTIVE.to_string()
            } else {
                opts.allow_directive.clone()
            },
            allowed_columns: opts.allowed_columns.iter().cloned().collect(),
            allowed_tables: opts.allowed_tables.iter().cloned().collect(),
        },
    }
}

#[cfg(test)]
mod tests;
