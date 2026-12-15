use super::{Tracked, RULE_ID};
use no_mistakes_postgres_engine::statements::{SqlColumnClause, SqlColumnUseFact};
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, SqlObligationVerdict, SqlVerdictStatus};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn has_tracked_candidate(
    use_: &SqlColumnUseFact,
    unresolved_table: &str,
    tracked: &[Tracked],
    active: Option<&[Tracked]>,
) -> bool {
    let mut all = tracked.iter().chain(active.into_iter().flatten());
    if use_.table.is_empty() {
        let Some(candidates) = use_.candidate_tables.as_ref() else {
            return false;
        };
        all.any(|item| {
            item.column == use_.column
                && candidates.iter().any(|candidate| {
                    let suffix = relation_suffix_key(candidate);
                    if suffix == candidate.as_str() {
                        relation_suffix_key(&item.identity) == suffix
                    } else {
                        item.identity == *candidate
                    }
                })
        })
    } else {
        let suffix = relation_suffix_key(unresolved_table);
        all.any(|item| item.column == use_.column && relation_suffix_key(&item.identity) == suffix)
    }
}

pub(super) fn sql_finding(file: &str, line: usize, message: &str, target: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: {message}"),
        import: None,
        target: Some(target.to_string()),
    }
}

pub(super) fn unresolved_search_path_message(table: &str, column: &str) -> String {
    format!(
        "predicate on `{table}.{column}` cannot be checked because search_path leaves `{table}` unresolved; qualify the table name or set unanalyzableSql: ignore"
    )
}

pub(super) fn unresolved_search_path_advisory(
    profile: &EmbeddedSqlOptions,
    file: &str,
    source: &str,
    line: usize,
    clause: SqlColumnClause,
    table: &str,
    column: &str,
) -> SqlObligationVerdict {
    SqlObligationVerdict {
        profile: profile.clone(),
        rule: RULE_ID.to_string(),
        application: None,
        subcheck: match clause {
            SqlColumnClause::Where => "where",
            SqlColumnClause::Join => "join",
            SqlColumnClause::OrderBy => "order-by",
        }
        .to_string(),
        file: file.to_string(),
        span: line_span(source, line),
        status: SqlVerdictStatus::Abstain,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: Vec::new(),
        residual_reasons: vec![format!(
            "search_path leaves predicate target `{table}` unresolved when checking `{column}`"
        )],
    }
}

fn line_span(source: &str, line: usize) -> (u32, u32) {
    let target = line.max(1);
    let mut start = 0usize;
    let mut current = 1usize;
    for (index, byte) in source.bytes().enumerate() {
        if byte != b'\n' {
            continue;
        }
        if current == target {
            return (start as u32, (index + 1) as u32);
        }
        current += 1;
        start = index + 1;
    }
    (start as u32, source.len() as u32)
}

pub(super) fn message(clause: SqlColumnClause, column: &Tracked) -> String {
    let context = match clause {
        SqlColumnClause::Where => format!("WHERE filters {}.{}", column.table, column.column),
        SqlColumnClause::Join => format!("JOIN ON compares {}.{}", column.table, column.column),
        SqlColumnClause::OrderBy => format!(
            "ORDER BY {}.{} sorts by a column generated from {}",
            column.table, column.column, column.source
        ),
    };
    let expression = column
        .function
        .as_ref()
        .map(|function| format!("{function}({})", column.source))
        .unwrap_or_else(|| format!("a configured expression using {}", column.source));
    format!("{context}, which is generated from {expression}; consider using {source} directly with a bound or ordering that preserves the generation expression's semantics and uses an appropriate index", source = column.source)
}
