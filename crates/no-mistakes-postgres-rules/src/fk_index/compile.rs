use super::{Options as EvalOptions, DEFAULT_ALLOW_DIRECTIVE};
use no_mistakes_postgres_engine::PostgresSchemaOptions;
use no_mistakes_rule_kernel::config_entries::entry_indexes;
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
            allowed_columns: entry_indexes(&opts.allowed_columns),
            allowed_tables: entry_indexes(&opts.allowed_tables),
            config: Default::default(),
        },
    }
}

#[cfg(test)]
mod tests;
