use super::ExecutedPostgresSql;
use crate::{EmbeddedSqlCall, EmbeddedSqlKind};
use no_mistakes_postgres_sql::annotation::leading_query_annotation;
use no_mistakes_postgres_sql::{classify_sql_access, SqlAccess};

pub fn project_calls(file_name: &str, calls: Vec<EmbeddedSqlCall>) -> Vec<ExecutedPostgresSql> {
    let mut statements = Vec::new();
    for call in calls {
        if call.variants.is_empty() {
            let values_only = call.kind != EmbeddedSqlKind::Dynamic
                && only_value_binds(
                    call.sql_text.as_deref(),
                    &call.recovered_placeholder_positions,
                );
            statements.push(statement(
                file_name,
                call.line,
                call.sql_text,
                call.kind != EmbeddedSqlKind::Dynamic
                    && call.recovered_placeholder_positions.is_empty(),
                values_only,
                call.kind,
            ));
        } else {
            let truncated = call.variants_truncated();
            for variant in call.variants {
                let values_only = !truncated
                    && only_value_binds(
                        Some(&variant.sql_text),
                        &variant.recovered_placeholder_positions,
                    );
                let mut projected = statement(
                    file_name,
                    call.line,
                    Some(variant.sql_text),
                    !truncated && variant.recovered_placeholder_positions.is_empty(),
                    values_only,
                    if truncated {
                        EmbeddedSqlKind::Dynamic
                    } else {
                        EmbeddedSqlKind::Composed
                    },
                );
                if truncated {
                    projected.incomplete_reason = Some("sql-variants-truncated".into());
                }
                statements.push(projected);
            }
        }
    }
    statements
}

pub(crate) fn only_value_binds(text: Option<&str>, positions: &[(u32, u32)]) -> bool {
    let Some(text) = text.filter(|_| !positions.is_empty()) else {
        return false;
    };
    let (mut line, mut column, mut found) = (1, 1, 0);
    for character in text.chars() {
        if positions.get(found) == Some(&(line, column)) {
            if character != '$' {
                return false;
            }
            found += 1;
            if found == positions.len() {
                return true;
            }
        }
        if character == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    false
}

fn statement(
    file_name: &str,
    line: u32,
    sql_text: Option<String>,
    complete: bool,
    only_value_placeholders: bool,
    kind: EmbeddedSqlKind,
) -> ExecutedPostgresSql {
    let annotation = sql_text
        .as_deref()
        .and_then(leading_query_annotation)
        .map(str::to_owned);
    // Text that is incomplete for more than value binds may be a prefix.
    let access = sql_text.as_deref().map_or(SqlAccess::Unknown, |sql| {
        classify_sql_access(sql, !complete && !only_value_placeholders)
    });
    ExecutedPostgresSql {
        file_name: file_name.to_string(),
        line,
        annotation,
        sql_text,
        complete,
        only_value_placeholders,
        kind,
        incomplete_reason: (!complete && !only_value_placeholders)
            .then(|| "unresolved-sql-fragment".into()),
        access,
    }
}

/// Keep the annotation evaluator in the caller and project its recovered alternatives here.
pub fn append_imported<'a, T: 'a>(
    out: &mut Vec<ExecutedPostgresSql>,
    outputs: &mut Option<Box<crate::embedded::walk::outputs::Facts>>,
    source: &super::ExecutedPostgresSource,
    embedded: &crate::EmbeddedSqlFileFacts,
    lookup: impl Fn(&(std::path::PathBuf, (u32, u32))) -> Option<&'a Result<Vec<T>, &'static str>>,
    fields: impl Fn(&T) -> (&str, bool, bool),
) {
    use std::path::Path;
    for (index, call) in embedded.calls.iter().enumerate() {
        let mut statements_for_call = project_calls(&source.file_name, vec![call.clone()]);
        if !call.variants_truncated()
            && (call.kind == EmbeddedSqlKind::ImmutableLocal
                || call.kind == EmbeddedSqlKind::Dynamic
                || call.kind == EmbeddedSqlKind::Composed
                || !call.recovered_placeholder_positions.is_empty())
        {
            let key = (
                no_mistakes_rule_kernel::paths::normalize_path(Path::new(&source.file_name)),
                embedded.call_spans[index],
            );
            if let Some(projected) = lookup(&key) {
                if let Some(alternatives) =
                    projected.as_ref().ok().filter(|values| !values.is_empty())
                {
                    statements_for_call = alternatives
                        .iter()
                        .map(|candidate| {
                            let (text, complete, only_value_placeholders) = fields(candidate);
                            statement(
                                &source.file_name,
                                call.line,
                                Some(text.to_owned()),
                                complete,
                                only_value_placeholders,
                                EmbeddedSqlKind::Composed,
                            )
                        })
                        .collect();
                } else {
                    // A semantic execution with an unproven mutable
                    // effect cannot inherit a complete lexical result.
                    statements_for_call = vec![statement(
                        &source.file_name,
                        call.line,
                        None,
                        false,
                        false,
                        EmbeddedSqlKind::Dynamic,
                    )];
                    statements_for_call[0].incomplete_reason = Some(
                        projected
                            .as_ref()
                            .err()
                            .copied()
                            .unwrap_or("unresolved-value-or-effect")
                            .into(),
                    );
                }
            }
        }
        if let Some(facts) = outputs {
            facts.execution(embedded.call_spans[index], &statements_for_call);
        }
        out.extend(statements_for_call);
    }
}

#[cfg(test)]
mod tests;
