mod eval;
pub use eval::evaluate_sql_batch;

use super::RULE_ID;
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{SqlSchemaFileFacts, SqlStatementFileFacts};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SqlInput {
    pub file_name: String,
    pub sql: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct BatchPolicyOptions {
    pub replay_safe_trigger_functions: Vec<String>,
    pub trigger_written_columns: HashMap<String, Vec<String>>,
    #[serde(default = "default_true")]
    pub check_convergence: bool,
    #[serde(default = "default_true")]
    pub check_volatility: bool,
    #[serde(default = "default_true")]
    pub check_arbiter: bool,
    #[serde(default = "default_true")]
    pub check_triggers: bool,
    #[serde(default = "default_true")]
    pub check_generated: bool,
    pub unanalyzable: Option<Unanalyzable>,
    pub unanalyzable_sql: Option<String>,
}

impl Default for BatchPolicyOptions {
    fn default() -> Self {
        Self {
            replay_safe_trigger_functions: Vec::new(),
            trigger_written_columns: HashMap::new(),
            check_convergence: true,
            check_volatility: true,
            check_arbiter: true,
            check_triggers: true,
            check_generated: true,
            unanalyzable: None,
            unanalyzable_sql: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlParseDiagnostic {
    pub file_name: String,
    pub line: usize,
    pub column: usize,
    pub head: String,
    pub procedural_body: bool,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchReport {
    pub findings: Vec<RuleFinding>,
    pub advisories: Vec<RuleFinding>,
    pub diagnostics: Vec<SqlParseDiagnostic>,
}

pub(super) fn resolve_unanalyzable(options: &BatchPolicyOptions) -> Result<(Unanalyzable, bool)> {
    let legacy = match options.unanalyzable_sql.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(raw) if raw.eq_ignore_ascii_case("fail") || raw.eq_ignore_ascii_case("report") => {
            Some(Unanalyzable::Report)
        }
        Some(raw) if raw.eq_ignore_ascii_case("advise") => Some(Unanalyzable::Advise),
        Some(raw) if raw.eq_ignore_ascii_case("ignore") => Some(Unanalyzable::Ignore),
        Some(other) => {
            bail!("{RULE_ID} option unanalyzableSql: expected `fail`, `report`, `advise`, or `ignore`, got `{other}`")
        }
    };
    let explicit = options.unanalyzable.is_some() || legacy.is_some();
    let effective = options
        .unanalyzable
        .or(legacy)
        .unwrap_or(Unanalyzable::Report);
    Ok((effective, explicit))
}

pub(super) fn collect_parse_diagnostics(
    file_name: &str,
    schema: &SqlSchemaFileFacts,
    statements: &SqlStatementFileFacts,
    out: &mut Vec<SqlParseDiagnostic>,
) {
    let mut file_diags = Vec::new();
    for stmt in &schema.unanalyzable_statements {
        if stmt.schema_unanalyzable || stmt.statement_unanalyzable {
            push_unique_diagnostic(file_name, stmt, &mut file_diags);
        }
    }
    for stmt in statements
        .parse_failures
        .iter()
        .chain(&statements.dynamic_execute_parse_failures)
    {
        if stmt.insert_keyword_count > stmt.recovered_insert_count {
            push_unique_diagnostic(file_name, stmt, &mut file_diags);
        }
    }
    if file_diags.is_empty()
        && statements.parse_failures.is_empty()
        && statements.parse_failed
        && statements.insert_keyword_count > statements.inserts.len()
    {
        let line = statements.origin_line.max(1);
        file_diags.push(SqlParseDiagnostic {
            file_name: file_name.to_string(),
            line,
            column: 1,
            head: "<unparseable>".to_string(),
            procedural_body: false,
            message: format!("{file_name}:{line}: SQL could not be parsed for {RULE_ID}"),
        });
    }
    file_diags.sort_by_key(|diag| (diag.line, diag.column));
    out.extend(file_diags);
}

fn push_unique_diagnostic(
    file_name: &str,
    stmt: &no_mistakes_postgres_engine::SqlUnanalyzableStatement,
    out: &mut Vec<SqlParseDiagnostic>,
) {
    let line = stmt.line.max(1);
    let column = stmt.column.max(1);
    let duplicate = out.iter().any(|existing| {
        existing.line == line
            && (existing.column == column
                || (existing.procedural_body && stmt.procedural_body && existing.head == stmt.head))
    });
    if duplicate {
        return;
    }
    out.push(SqlParseDiagnostic {
        file_name: file_name.to_string(),
        line,
        column,
        head: stmt.head.clone(),
        procedural_body: stmt.procedural_body,
        message: format!(
            "{file_name}:{line}: SQL statement `{}` could not be parsed for {RULE_ID}",
            stmt.head
        ),
    });
}
