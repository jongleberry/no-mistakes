//! Generated and trigger-maintained column write policy.
use anyhow::{bail, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
#[cfg(test)]
macro_rules! write_fixture {
    ($case:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/write-replay/", $case))
    };
}
mod catalog;
mod scan;
pub use scan::{
    call_anchors, extend_unanalyzable, extend_writes, judge, Catalogs, Evaluation,
    PositionalUncertainty, WriteScan,
};
pub const RULE_ID: &str = "postgres-no-generated-column-writes";
#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ExtraGeneratedColumn {
    pub table: String,
    pub column: String,
}

#[derive(Default)]
pub struct Policy {
    extra_generated_columns: Vec<ExtraGeneratedColumn>,
    trigger_maintained_columns: Vec<String>,
}
impl Policy {
    pub fn new(extra: &[ExtraGeneratedColumn], trigger: &[String]) -> Result<Self> {
        Ok(Self {
            extra_generated_columns: extra.to_vec(),
            trigger_maintained_columns: trigger_columns(trigger)?,
        })
    }
    pub fn has_trigger_columns(&self) -> bool {
        !self.trigger_maintained_columns.is_empty()
    }
}
#[cfg(test)]
mod tests;
fn trigger_columns(values: &[String]) -> Result<Vec<String>> {
    let mut names = Vec::new();
    let mut seen = Vec::new();
    for value in values {
        let name = value.trim();
        if name.is_empty() {
            bail!("{RULE_ID} option triggerMaintainedColumns: empty column name");
        }
        let key = name.to_ascii_lowercase();
        if seen.contains(&key) {
            bail!("{RULE_ID} option triggerMaintainedColumns: duplicate entry {key}");
        }
        seen.push(key);
        names.push(name.to_string());
    }
    Ok(names)
}

fn finding(file: &str, line: usize, table: &str, column: &str) -> RuleFinding {
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: do not write generated column `{table}.{column}`; \
PostgreSQL computes GENERATED ALWAYS columns — omit it from INSERT/UPDATE and write the source column instead"
        ),
        import: Some(format!("{table}.{column}")),
        target: Some(column.to_string()), uncovered_lines: Vec::new()
    }
}

fn trigger_finding(file: &str, line: usize, table: &str, column: &str) -> RuleFinding {
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: do not write trigger-maintained column `{table}.{column}`; \
it is listed in triggerMaintainedColumns, so the database sets it — remove it from the INSERT/UPDATE"
        ),
        import: Some(format!("{table}.{column}")),
        target: Some(column.to_string()), uncovered_lines: Vec::new()
    }
}

fn unanalyzable_finding(file: &str, line: usize) -> RuleFinding {
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: executed SQL is not statically recoverable, so a write to a generated or trigger-maintained column cannot be ruled out; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore"
        ),
        import: None,
        target: Some("unanalyzable".to_string()), uncovered_lines: Vec::new()
    }
}
