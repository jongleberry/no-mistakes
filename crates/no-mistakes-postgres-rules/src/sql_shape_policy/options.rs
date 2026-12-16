use super::{
    banned_shapes, configure_embedded_profile, functions, iteration, lookup_inserts, BannedShapes,
    EmbeddedSqlOptions, RULE_ID,
};
use anyhow::Result;
use no_mistakes_postgres_engine::PostgresSchemaOptions;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub sql_include: Vec<String>,
    pub schema_catalog_path: String,
    #[serde(default)]
    pub sql_include_locked: bool,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub trusted_sql_tags: Vec<no_mistakes_postgres_engine::TrustedSqlTag>,
    pub upsert_overwrite_reasons: std::collections::BTreeMap<String, String>,
    pub default_search_path: Vec<String>,
    pub lookup_tables: Vec<String>,
    pub banned_shapes: Vec<String>,
    pub unanalyzable_sql: String,
    pub shape_options: iteration::ShapeOptions,
}

pub struct Policy<A> {
    pub audit: Option<A>,
    include: GlobMatcher,
    exclude: GlobMatcher,
    pub schema: PostgresSchemaOptions,
    pub schema_catalog_path: String,
    pub embedded: EmbeddedSqlOptions,
    pub fail_unanalyzable: bool,
    pub fail_standalone_unanalyzable: bool,
    pub advise_unanalyzable: bool,
    pub shapes: BannedShapes,
    pub iteration: iteration::IterationOptions,
    pub banned_functions: Vec<functions::CompiledFunction>,
    pub upsert_overwrite_reasons: std::collections::BTreeMap<String, String>,
    pub default_search_path: Vec<String>,
    pub lookup_tables: std::collections::BTreeSet<String>,
}

impl<A> Policy<A> {
    pub fn includes(&self, rel: &str) -> bool {
        (self.include.is_empty() || self.include.is_match(rel))
            && (self.exclude.is_empty() || !self.exclude.is_match(rel))
    }
}

pub fn compile_options<A>(opts: &Options) -> Result<Policy<A>> {
    let include = GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?;
    let exclude = GlobMatcher::new(&opts.exclude, &format!("{RULE_ID} exclude"))?;
    let shapes = banned_shapes(&opts.banned_shapes)?;
    let lookup_tables =
        lookup_inserts::compile(&opts.lookup_tables, shapes.lookup_insert_before_read)?;
    let mut embedded = EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
        .with_extra_executor_names(opts.extra_executor_names.as_deref())
        .with_exclude_executor_names(&opts.exclude_executor_names)
        .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
        .with_trusted_sql_tags(&opts.trusted_sql_tags);
    configure_embedded_profile(&mut embedded, &opts.banned_shapes);
    let fail_unanalyzable = no_mistakes_postgres_engine::rule_options::fail_unanalyzable_sql(
        RULE_ID,
        &opts.unanalyzable_sql,
    )?;
    Ok(Policy {
        audit: None,
        include,
        exclude,
        schema_catalog_path: opts.schema_catalog_path.clone(),
        schema: PostgresSchemaOptions {
            sql_include: no_mistakes_postgres_sql::sql_include_policy::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
        embedded,
        lookup_tables,
        fail_unanalyzable,
        fail_standalone_unanalyzable: fail_unanalyzable,
        advise_unanalyzable: opts.unanalyzable_sql.trim().eq_ignore_ascii_case("advise"),
        shapes,
        default_search_path: opts.default_search_path.clone(),
        upsert_overwrite_reasons: opts.upsert_overwrite_reasons.clone(),
        banned_functions: functions::compile(
            &opts.shape_options.banned_function_call,
            shapes.banned_function_call,
        )?,
        iteration: iteration::compile(&opts.shape_options)?,
    })
}
