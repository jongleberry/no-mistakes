use super::RULE_ID;
use crate::codebase::postgres::{normalize_schema_catalog_path, require_catalog_path};
use crate::codebase::ts_source::is_portably_absolute_path;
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

pub(in crate::codebase::rules) struct Compiled {
    pub(super) schema_catalog_path: String,
    pub(super) baseline_file: PathBuf,
    pub(super) shapes: Vec<Shape>,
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
    Ok(Compiled {
        schema_catalog_path: configured.schema_catalog_path,
        baseline_file,
        shapes,
    })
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
