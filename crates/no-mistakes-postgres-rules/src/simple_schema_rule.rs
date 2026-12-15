use no_mistakes_postgres_engine::PostgresSchemaOptions;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub sql_include: Vec<String>,
    #[serde(default)]
    pub sql_include_locked: bool,
}

pub struct CompiledOptions {
    pub schema: PostgresSchemaOptions,
}

pub fn compile_options(opts: &Options) -> CompiledOptions {
    CompiledOptions {
        schema: PostgresSchemaOptions {
            sql_include: no_mistakes_postgres_sql::sql_include_policy::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
    }
}

#[cfg(test)]
mod tests;
