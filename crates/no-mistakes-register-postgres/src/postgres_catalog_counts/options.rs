use super::RULE_ID;
use anyhow::{ensure, Result};
use no_mistakes_core::codebase::postgres::{
    compile_sql_include, normalize_schema_catalog_path, require_catalog_path, EmbeddedSqlOptions,
    PostgresSchemaOptions, TrustedSqlTag,
};
use no_mistakes_core::codebase::rules::selected_files::RuleGlobFilter;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_postgres_engine::ExecutorOption;
use no_mistakes_postgres_rules::catalog_counts::{
    options as selectors,
    options::{Shape, ShapeOptions},
};
use no_mistakes_rule_kernel::paths::is_portably_absolute_path;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    include: Vec<String>,
    exclude: Vec<String>,
    schema_catalog_path: String,
    baseline_file: String,
    sql_include: Vec<String>,
    shapes: Vec<ShapeOptions>,
    import_specifier: String,
    executor_names: Vec<String>,
    extra_executor_names: Option<Vec<String>>,
    exclude_executor_names: Vec<String>,
    executor_factory_names: Vec<String>,
    executor_type_names: Vec<String>,
    executor_option_properties: Vec<String>,
    executor_options: Vec<ExecutorOption>,
    trusted_sql_tags: Vec<TrustedSqlTag>,
    pub(crate) unanalyzable_sql: String,
}

pub(crate) struct Compiled {
    pub(super) paths: RuleGlobFilter,
    pub(super) schema_catalog_path: String,
    pub(super) baseline_file: PathBuf,
    pub(super) shapes: Vec<Shape>,
    pub(super) sql: Option<PostgresSchemaOptions>,
    pub(super) embedded: EmbeddedSqlOptions,
    pub(super) scan_embedded: bool,
    pub(super) fail_unanalyzable: bool,
    pub(super) advise_unanalyzable: bool,
}

pub(crate) fn compile(rule: &RuleDef) -> Result<Compiled> {
    compile_options(rule.try_rule_options()?)
}

pub(crate) fn compile_strict(rule: &RuleDef) -> Result<Compiled> {
    compile_options(rule.strict_rule_options()?)
}

fn compile_options(configured: Options) -> Result<Compiled> {
    let embedded =
        EmbeddedSqlOptions::configured(&configured.import_specifier, &configured.executor_names)
            .with_extra_executor_names(configured.extra_executor_names.as_deref())
            .with_exclude_executor_names(&configured.exclude_executor_names)
            .with_scoped_executors(
                &configured.executor_factory_names,
                &configured.executor_type_names,
            )
            .with_executor_option_properties(&configured.executor_option_properties)
            .with_executor_options(&configured.executor_options)
            .with_trusted_sql_tags(&configured.trusted_sql_tags);
    let scan_embedded = embedded.selects_executors();
    let unanalyzable = no_mistakes_core::codebase::postgres::unanalyzable_sql_mode(
        RULE_ID,
        &configured.unanalyzable_sql,
    )?;
    require_catalog_path(RULE_ID, &configured.schema_catalog_path)?;
    let baseline_file = Path::new(&configured.baseline_file);
    ensure!(
        !is_portably_absolute_path(baseline_file) && !configured.baseline_file.contains('\\'),
        "{RULE_ID} option baselineFile: expected a repository-relative path"
    );
    let baseline_file = normalize_schema_catalog_path(&configured.baseline_file).map_err(|_| {
        anyhow::anyhow!("{RULE_ID} option baselineFile: expected a repository-relative path")
    })?;
    let shapes = selectors::compile(configured.shapes)?;
    let scan_embedded = scan_embedded && shapes.iter().any(Shape::is_sql_shape);
    let sql = shapes
        .iter()
        .any(Shape::requires_sql)
        .then(|| -> Result<_> {
            ensure!(
                !configured.sql_include.is_empty() || scan_embedded,
                "{RULE_ID} option sqlInclude: select SQL files for SQL count shapes, or configure executor selection for embedded SQL"
            );
            compile_sql_include(&configured.sql_include)?;
            Ok(PostgresSchemaOptions {
                sql_include: configured.sql_include,
            })
        })
        .transpose()?;
    Ok(Compiled {
        paths: RuleGlobFilter::new(RULE_ID, &configured.include, &configured.exclude)?,
        schema_catalog_path: configured.schema_catalog_path,
        baseline_file,
        shapes,
        sql,
        embedded,
        scan_embedded,
        fail_unanalyzable: unanalyzable
            == no_mistakes_core::codebase::postgres::UnanalyzableSqlMode::Fail,
        advise_unanalyzable: unanalyzable
            == no_mistakes_core::codebase::postgres::UnanalyzableSqlMode::Advise,
    })
}

pub(crate) fn trigger_functions_unresolved(
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    rule: &RuleDef,
) -> bool {
    rule.try_rule_options::<Options>().is_ok_and(|opts| {
        no_mistakes_postgres_rules::catalog_counts::trigger_functions_unresolved(
            catalog,
            opts.shapes,
        )
    })
}
