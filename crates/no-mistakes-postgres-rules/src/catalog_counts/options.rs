use super::RULE_ID;
use anyhow::{ensure, Context, Result};
use regex::Regex;
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShapeOptions {
    name: String,
    pub(super) select: Kind,
    #[serde(default)]
    exclude: Vec<String>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum Kind {
    #[serde(deserialize_with = "no_mistakes_rule_kernel::validate_options::deserialize_no_fields")]
    Tables,
    #[serde(deserialize_with = "no_mistakes_rule_kernel::validate_options::deserialize_no_fields")]
    Triggers,
    #[serde(deserialize_with = "no_mistakes_rule_kernel::validate_options::deserialize_no_fields")]
    TriggerCrossTableWrite,
    #[serde(deserialize_with = "no_mistakes_rule_kernel::validate_options::deserialize_no_fields")]
    TriggerRowLock,
    #[serde(deserialize_with = "no_mistakes_rule_kernel::validate_options::deserialize_no_fields")]
    SqlUnanalyzable,
    SqlShape {
        shape: no_mistakes_postgres_sql::SqlQueryComplexity,
    },
    #[serde(deserialize_with = "no_mistakes_rule_kernel::validate_options::deserialize_no_fields")]
    Indexes,
    #[serde(rename_all = "camelCase")]
    TableColumns { columns: Vec<String> },
    #[serde(rename_all = "camelCase")]
    TableName { pattern: String },
    #[serde(rename_all = "camelCase")]
    ColumnName { pattern: String },
    #[serde(rename_all = "camelCase")]
    TableIndexCount { above: usize },
}

impl Kind {
    pub(super) fn is_trigger_body(&self) -> bool {
        matches!(self, Self::TriggerCrossTableWrite | Self::TriggerRowLock)
    }
}

pub struct Shape {
    pub(super) name: String,
    pub(super) kind: Kind,
    pub(super) pattern: Option<Regex>,
    pub(super) exclude: Vec<Regex>,
}

pub fn compile(shapes: Vec<ShapeOptions>) -> Result<Vec<Shape>> {
    let mut names = BTreeSet::new();
    let mut compiled = Vec::new();
    for shape in shapes {
        ensure!(
            !shape.name.trim().is_empty() && names.insert(shape.name.clone()),
            "{RULE_ID} option shapes: expected unique nonempty names, got {:?}",
            shape.name
        );
        compiled.push(compile_shape(shape)?);
    }
    Ok(compiled)
}

impl Shape {
    pub fn requires_sql(&self) -> bool {
        matches!(self.kind, Kind::SqlShape { .. } | Kind::SqlUnanalyzable)
    }

    pub fn is_sql_shape(&self) -> bool {
        matches!(self.kind, Kind::SqlShape { .. })
    }
}

pub(super) fn compile_shape(shape: ShapeOptions) -> Result<Shape> {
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
