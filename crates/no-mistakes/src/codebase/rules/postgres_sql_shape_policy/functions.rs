use super::{scan::finding, BannedShapes, BANNED_FUNCTION_CALL};
use crate::codebase::postgres::{SqlFunctionCallFact, SqlFunctionClause, SqlStatementFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;

mod compile;
pub(super) use compile::compile;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct BannedFunctionCall {
    functions: Vec<FunctionEntry>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum FunctionEntry {
    Name(String),
    Scoped(FunctionOptions),
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct FunctionOptions {
    name: String,
    clauses: Option<Vec<String>>,
    hint: Option<String>,
}

pub(super) struct CompiledFunction {
    name: Vec<String>,
    clauses: Option<Vec<SqlFunctionClause>>,
    hint: Option<String>,
}

impl CompiledFunction {
    fn matching_clause(&self, call: &SqlFunctionCallFact) -> Option<Option<SqlFunctionClause>> {
        let Some(clauses) = &self.clauses else {
            return Some(None);
        };
        call.clause
            .filter(|clause| clauses.contains(clause))
            .or_else(|| {
                (call.in_cte && clauses.contains(&SqlFunctionClause::Cte))
                    .then_some(SqlFunctionClause::Cte)
            })
            .map(Some)
    }
}

pub(super) fn located_findings(
    file: &str,
    facts: &SqlStatementFileFacts,
    shapes: &BannedShapes,
    names: &[CompiledFunction],
    line_at: impl Fn(usize) -> usize,
) -> Vec<(usize, RuleFinding)> {
    findings_with_context(file, facts, shapes, names, line_at, true)
}

pub(super) fn findings_with_context(
    file: &str,
    facts: &SqlStatementFileFacts,
    shapes: &BannedShapes,
    names: &[CompiledFunction],
    line_at: impl Fn(usize) -> usize,
    clause_known: bool,
) -> Vec<(usize, RuleFinding)> {
    if !shapes.banned_function_call {
        return Vec::new();
    }
    facts.function_calls.iter().enumerate().filter_map(|(index, call)| {
        let (entry, clause) = names.iter().find_map(|entry| {
            if entry.name != call.name_parts && (entry.name.len() != 1 || entry.name.last() != call.name_parts.last()) {
                return None;
            }
            if !clause_known && entry.clauses.is_some() {
                return None;
            }
            entry.matching_clause(call).map(|clause| (entry, clause))
        })?;
        let text = if let Some(clause) = clause {
            format!("{}() is banned in {}", scoped_spelling(&call.name_parts), clause.label())
        } else {
            let spelling = call.name_parts.iter().map(|part| format!("\"{}\"", part.replace('"', "\"\""))).collect::<Vec<_>>().join(".");
            format!("function call {spelling} is banned by this SQL shape policy; remove the call or replace it with an allowed operation")
        };
        let text = entry.hint.as_ref().map_or_else(|| text.clone(), |hint| format!("{text}; {hint}"));
        Some((index, finding(file, line_at(call.line), &text, BANNED_FUNCTION_CALL)))
    }).collect()
}

// Quote decoded components when unquoted SQL would change their identity.
fn scoped_spelling(parts: &[String]) -> String {
    parts
        .iter()
        .map(|part| {
            let mut chars = part.chars();
            let ordinary = chars
                .next()
                .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
                && chars
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '$');
            let ordinary = ordinary
                && sqlparser::keywords::ALL_KEYWORDS
                    .binary_search(&part.to_ascii_uppercase().as_str())
                    .is_err();
            if ordinary {
                part.clone()
            } else {
                format!("\"{}\"", part.replace('"', "\"\""))
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}
