use super::RULE_ID;
use crate::codebase::postgres::{
    compile_sql_include, normalize_schema_catalog_path, require_catalog_path, PostgresSchemaOptions,
};
use crate::codebase::ts_source::is_portably_absolute_path;
use crate::config::v2::schema::RuleDef;
use anyhow::{ensure, Result};
use no_mistakes_postgres_rules::catalog_counts::{
    options as selectors,
    options::{Shape, ShapeOptions},
};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(in crate::codebase::rules) struct Options {
    schema_catalog_path: String,
    baseline_file: String,
    sql_include: Vec<String>,
    shapes: Vec<ShapeOptions>,
}

pub(in crate::codebase::rules) struct Compiled {
    pub(super) schema_catalog_path: String,
    pub(super) baseline_file: PathBuf,
    pub(super) shapes: Vec<Shape>,
    pub(super) sql: Option<PostgresSchemaOptions>,
}

pub(in crate::codebase::rules) fn compile(configured: Options) -> Result<Compiled> {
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
    let sql = shapes
        .iter()
        .any(Shape::requires_sql)
        .then(|| -> Result<_> {
            ensure!(
                !configured.sql_include.is_empty(),
                "{RULE_ID} option sqlInclude: select SQL files for SQL count shapes"
            );
            compile_sql_include(&configured.sql_include)?;
            Ok(PostgresSchemaOptions {
                sql_include: configured.sql_include,
            })
        })
        .transpose()?;
    Ok(Compiled {
        schema_catalog_path: configured.schema_catalog_path,
        baseline_file,
        shapes,
        sql,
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
