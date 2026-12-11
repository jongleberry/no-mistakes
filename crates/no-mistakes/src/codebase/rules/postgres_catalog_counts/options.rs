use super::RULE_ID;
use crate::codebase::postgres::{
    compile_sql_include, normalize_schema_catalog_path, require_catalog_path, PostgresSchemaOptions,
};
use crate::codebase::ts_source::is_portably_absolute_path;
use crate::config::v2::schema::RuleDef;
use anyhow::{ensure, Context, Result};
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(in crate::codebase::rules) struct Options {
    schema_catalog_path: String,
    baseline_file: String,
    sql_include: Vec<String>,
    shapes: Vec<ShapeOptions>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ShapeOptions {
    name: String,
    select: Kind,
    #[serde(default)]
    exclude: Vec<String>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum Kind {
    Tables,
    Triggers,
    TriggerCrossTableWrite,
    TriggerRowLock,
    SqlUnanalyzable,
    SqlShape {
        shape: no_mistakes_postgres_sql::SqlQueryComplexity,
    },
    Indexes,
    #[serde(rename_all = "camelCase")]
    TableColumns {
        columns: Vec<String>,
    },
    #[serde(rename_all = "camelCase")]
    TableName {
        pattern: String,
    },
    #[serde(rename_all = "camelCase")]
    ColumnName {
        pattern: String,
    },
    #[serde(rename_all = "camelCase")]
    TableIndexCount {
        above: usize,
    },
}

impl Kind {
    pub(super) fn is_trigger_body(&self) -> bool {
        matches!(self, Self::TriggerCrossTableWrite | Self::TriggerRowLock)
    }
}

pub(in crate::codebase::rules) struct Compiled {
    pub(super) schema_catalog_path: String,
    pub(super) baseline_file: PathBuf,
    pub(super) shapes: Vec<Shape>,
    pub(super) sql: Option<PostgresSchemaOptions>,
}

pub(super) struct Shape {
    pub(super) name: String,
    pub(super) kind: Kind,
    pub(super) pattern: Option<Regex>,
    pub(super) exclude: Vec<Regex>,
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
    let mut names = BTreeSet::new();
    let mut shapes = Vec::new();
    for shape in configured.shapes {
        ensure!(
            !shape.name.trim().is_empty() && names.insert(shape.name.clone()),
            "{RULE_ID} option shapes: expected unique nonempty names, got {:?}",
            shape.name
        );
        shapes.push(compile_shape(shape)?);
    }
    let sql = shapes
        .iter()
        .any(|shape| matches!(shape.kind, Kind::SqlShape { .. } | Kind::SqlUnanalyzable))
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

pub(super) fn trigger_body_shapes(rule: &RuleDef) -> Result<Vec<Shape>> {
    rule.try_rule_options::<Options>()?
        .shapes
        .into_iter()
        .filter(|shape| shape.select.is_trigger_body())
        .map(compile_shape)
        .collect()
}

fn compile_shape(shape: ShapeOptions) -> Result<Shape> {
    let pattern = match &shape.select {
        Kind::TableName { pattern } | Kind::ColumnName { pattern } => {
            Some(Regex::new(pattern).with_context(|| format!("{RULE_ID} option shapes.pattern"))?)
        }
        Kind::TableColumns { columns } => {
            ensure!(
                !columns.is_empty() && columns.iter().all(|name| !name.trim().is_empty()),
                "{RULE_ID} option shapes.columns: expected one or more nonempty column names"
            );
            None
        }
        _ => None,
    };
    let exclude = shape
        .exclude
        .iter()
        .map(|pattern| Regex::new(pattern).context(format!("{RULE_ID} option shapes.exclude")))
        .collect::<Result<_>>()?;
    Ok(Shape {
        name: shape.name,
        kind: shape.select,
        pattern,
        exclude,
    })
}
