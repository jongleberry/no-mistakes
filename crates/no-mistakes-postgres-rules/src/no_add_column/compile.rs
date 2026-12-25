use super::AllowedMigration as RuleAllowedMigration;
use no_mistakes_postgres_engine::PostgresSchemaOptions;
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub sql_include: Vec<String>,
    #[serde(default)]
    pub sql_include_locked: bool,
    pub allowed_migrations: Vec<AllowedMigration>,
}

#[derive(Clone, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AllowedMigration {
    pub path: String,
    pub table: String,
    pub column: String,
    #[serde(rename = "type")]
    pub data_type: String,
    pub nullable: bool,
    pub default: Option<String>,
}

pub struct CompiledOptions {
    pub schema: PostgresSchemaOptions,
    pub allowed_migrations: Vec<RuleAllowedMigration>,
    pub missing: Vec<RuleFinding>,
    pub config: ConfigEntries,
}

pub fn compile_options(opts: &Options) -> CompiledOptions {
    CompiledOptions {
        schema: PostgresSchemaOptions {
            sql_include: no_mistakes_postgres_sql::sql_include_policy::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
        allowed_migrations: opts
            .allowed_migrations
            .iter()
            .map(|entry| RuleAllowedMigration {
                path: entry.path.clone(),
                table: entry.table.clone(),
                column: entry.column.clone(),
                data_type: entry.data_type.clone(),
                nullable: entry.nullable,
                default: entry.default.clone(),
            })
            .collect(),
        missing: Vec::new(),
        config: ConfigEntries::default(),
    }
}

#[cfg(test)]
mod tests;
