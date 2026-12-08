use super::{
    normalize_whitespace, FileInventory, Gap, LockHelperNames, Occurrence, PARSE_GAP, ROUTINE_GAP,
};
use crate::statements::SqlStatementFileFacts;
use no_mistakes_postgres_sql::SqlFunctionCallFact;

pub(super) const ADVISORY_GAP: &str = "advisory lock call could not be matched to its SQL source";

pub fn record_sql_statement(
    row: &mut FileInventory,
    statement: &SqlStatementFileFacts,
    helpers: &LockHelperNames,
    source: Option<&str>,
) {
    row.native_scan_failed |= statement.parse_failed && statement.no_complete_statements;
    row.parse_failure_lines
        .extend(statement.parse_failure_sites().map(|(site, line)| {
            if let crate::statements::SqlFactSite::ParseFailure(index) = site {
                statement.parse_failures[index].error_line.unwrap_or(line)
            } else {
                line
            }
        }));
    record_parse_failures(statement, source, &mut row.gaps);
    if !statement.parse_failed {
        row.sites.extend(sql_sites(helpers, statement));
        row.gaps.extend(
            statement
                .lock_inventory_unmatched_advisories
                .iter()
                .map(|&(line, _)| Gap {
                    line,
                    reason: ADVISORY_GAP,
                    fingerprint: sql_gap_fingerprint(line, source),
                }),
        );
    }
}

fn record_parse_failures(
    statement: &SqlStatementFileFacts,
    source: Option<&str>,
    gaps: &mut Vec<Gap>,
) {
    gaps.extend(statement.parse_failure_sites().map(|(_, line)| Gap {
        line,
        reason: PARSE_GAP,
        fingerprint: sql_gap_fingerprint(line, source),
    }));
    gaps.extend(statement.lock_inventory_unanalyzed.iter().map(|&line| Gap {
        line,
        reason: ROUTINE_GAP,
        fingerprint: sql_gap_fingerprint(line, source),
    }));
}

fn sql_gap_fingerprint(line: usize, source: Option<&str>) -> String {
    let Some(source) = source else {
        return String::new();
    };
    if let Some(tokens) = sql_statement_tokens_at_line(source, line) {
        return format!("sql:{tokens}");
    }
    let slice: String = source
        .lines()
        .skip(line.saturating_sub(1))
        .collect::<Vec<_>>()
        .join("\n");
    let statement = slice.split(';').next().unwrap_or(&slice);
    let normalized = normalize_whitespace(statement);
    if normalized.is_empty() {
        String::new()
    } else {
        format!("sql:{normalized}")
    }
}

fn sql_statement_tokens_at_line(source: &str, line: usize) -> Option<String> {
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::tokenizer::{Token, Tokenizer};
    use std::fmt::Write;

    let tokens = Tokenizer::new(&PostgreSqlDialect {}, source)
        .tokenize_with_location()
        .ok()?;
    for statement in tokens.split(|token| matches!(token.token, Token::SemiColon)) {
        let mut non_ws = statement
            .iter()
            .filter(|token| !matches!(token.token, Token::Whitespace(_)));
        let Some(first) = non_ws.next() else {
            continue;
        };
        let last = non_ws.clone().next_back().unwrap_or(first);
        let start_line = first.span.start.line as usize;
        let end_line = last.span.end.line as usize;
        if line < start_line || line > end_line {
            continue;
        }
        let mut normalized = String::new();
        for token in std::iter::once(first).chain(non_ws) {
            let lexeme = match &token.token {
                Token::Word(word) if word.quote_style.is_none() => word.value.to_ascii_lowercase(),
                other => other.to_string(),
            };
            let lexeme = if !matches!(
                &token.token,
                Token::EscapedStringLiteral(_) | Token::Word(_)
            ) && lexeme.contains("\r\n")
            {
                lexeme.replace("\r\n", "\n")
            } else {
                lexeme
            };
            let _ = write!(normalized, "{}:{lexeme}", lexeme.len());
        }
        return Some(normalized);
    }
    None
}

fn sql_sites<'a>(
    helpers: &'a LockHelperNames,
    statement: &'a SqlStatementFileFacts,
) -> impl Iterator<Item = Occurrence> + 'a {
    statement
        .lock_inventory
        .iter()
        .map(|lock| Occurrence {
            line: lock.line,
            column: lock.column,
            category: lock.category.clone(),
            fingerprint: lock.fingerprint.clone(),
        })
        .chain(
            statement
                .function_calls
                .iter()
                .filter_map(move |call| sql_helper(call, helpers)),
        )
}

pub fn sql_helper(call: &SqlFunctionCallFact, helpers: &LockHelperNames) -> Option<Occurrence> {
    let terminal = call.name_parts.last()?;
    let name = call.name_parts.join(".");
    helpers.matches_sql(&name, terminal).then(|| Occurrence {
        line: call.line,
        column: call.column,
        category: "helper".into(),
        fingerprint: format!("sql:{:?}", call.name_parts),
    })
}
