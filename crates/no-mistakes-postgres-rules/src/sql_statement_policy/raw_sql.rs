use super::RULE_ID;
use anyhow::{bail, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use oxc_syntax::identifier::is_identifier_name;
use serde::Deserialize;

/// One imported or global call whose arguments are exempt from `reportRawSqlLiterals`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RawSqlExemptCall {
    #[serde(default)]
    pub module: Option<String>,
    pub name: String,
}

pub(super) fn compile_exempt_calls(calls: &[RawSqlExemptCall]) -> Result<Vec<RawSqlExemptCall>> {
    let mut compiled = Vec::with_capacity(calls.len());
    for entry in calls {
        let module = match &entry.module {
            Some(module) => {
                let trimmed = module.trim();
                if trimmed.is_empty() {
                    bail!(
                        "{RULE_ID} option rawSqlExemptCalls: module must be non-empty when provided; omit module for a global call"
                    );
                }
                Some(trimmed.to_string())
            }
            None => None,
        };
        let name = entry.name.trim();
        if name.is_empty() || !is_valid_call_path(name) {
            bail!(
                "{RULE_ID} option rawSqlExemptCalls: invalid call name `{}`",
                entry.name
            );
        }
        compiled.push(RawSqlExemptCall {
            module,
            name: name.to_string(),
        });
    }
    compiled.sort();
    compiled.dedup();
    Ok(compiled)
}

fn is_valid_call_path(path: &str) -> bool {
    path.split('.')
        .all(|segment| !segment.is_empty() && is_identifier_name(segment))
}

pub fn raw_sql_literal_finding(file: &str, line: usize) -> RuleFinding {
    let line = line.max(1);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message: format!(
            "{file}:{line}: raw SQL literal is not allowed in files matching this rule; move SQL into a dedicated helper or exempt the call"
        ),
        import: None,
        target: Some("raw-sql-literal".into()),
    }
}
