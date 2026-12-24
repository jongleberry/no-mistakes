//! Generated column ownership and predicate checks over prepared PostgreSQL facts.
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, PostgresSchemaOptions, SqlColumnClause};
use serde::Deserialize;
pub mod compile;
#[cfg(test)]
#[macro_use]
mod tests;
#[cfg(test)]
mod options_tests;
mod scan;
mod validate;
pub use scan::{applied_moves, Evaluation};
pub const RULE_ID: &str = "postgres-generated-column-predicates";

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ExtraGeneratedColumn {
    pub table: String,
    pub column: String,
    pub source_column: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub schema_catalog_path: String,
    pub schema_catalog_paths: Vec<String>,
    sql_include: Vec<String>,
    #[serde(default)]
    sql_include_locked: bool,
    import_specifier: String,
    executor_names: Vec<String>,
    extra_executor_names: Option<Vec<String>>,
    exclude_executor_names: Vec<String>,
    executor_factory_names: Vec<String>,
    executor_type_names: Vec<String>,
    trusted_sql_tags: Vec<no_mistakes_postgres_engine::TrustedSqlTag>,
    unanalyzable_sql: String,
    pub functions: Option<Vec<String>>,
    require_argument_is_primary_key: Option<bool>,
    clauses: Option<Vec<String>>,
    extra_generated_columns: Vec<ExtraGeneratedColumn>,
}

pub struct CompiledOptions {
    pub schema_catalog_paths: Vec<String>,
    pub schema: PostgresSchemaOptions,
    pub embedded: EmbeddedSqlOptions,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
    pub functions: Vec<String>,
    pub require_primary_key: bool,
    pub where_clause: bool,
    pub join_clause: bool,
    pub order_clause: bool,
    extras: Vec<ExtraGeneratedColumn>,
}

impl CompiledOptions {
    fn clause_enabled(&self, clause: SqlColumnClause) -> bool {
        match clause {
            SqlColumnClause::Where => self.where_clause,
            SqlColumnClause::Join => self.join_clause,
            SqlColumnClause::OrderBy => self.order_clause,
        }
    }
}
