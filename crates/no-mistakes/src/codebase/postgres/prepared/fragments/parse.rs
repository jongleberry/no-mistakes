use super::SqlStatementFileFacts;
use crate::codebase::postgres::{
    statement_facts::SqlLocationDemand,
    statements::{
        extract_sql_statement_facts_with_policy,
        extract_sql_statement_facts_with_recovered_placeholders,
        extract_sql_variant_statement_facts, StatementPolicySources,
    },
};

pub(super) fn statement_facts(
    sql: &str,
    recovered_placeholder_positions: &[(u32, u32)],
    located: bool,
    call_fallback: bool,
) -> (SqlStatementFileFacts, String) {
    let direct = extract(
        sql,
        recovered_placeholder_positions,
        located,
        call_fallback,
        false,
    );
    if !direct.parse_failed {
        return (direct, sql.to_string());
    }
    let prefix = sql.trim_start();
    let query_tail = starts_with_clause(prefix, located);
    if !direct.selects.is_empty() && !(call_fallback && query_tail) {
        return (direct, sql.to_string());
    }
    let (prefix, wrapper) = if starts_with_boolean_connector(prefix) {
        let prefix = "SELECT 1 WHERE true ";
        (prefix, format!("{prefix}{sql}"))
    } else if query_tail {
        let prefix = "SELECT 1 ";
        (prefix, format!("{prefix}{sql}"))
    } else {
        let prefix = "SELECT 1 WHERE ";
        (prefix, format!("{prefix}{sql}"))
    };
    let wrapped_positions = prefix_positions(recovered_placeholder_positions, prefix);
    let facts = extract(
        &wrapper,
        &wrapped_positions,
        located,
        call_fallback,
        prefix.starts_with("SELECT 1 WHERE "),
    );
    (facts, wrapper)
}

fn extract(
    sql: &str,
    positions: &[(u32, u32)],
    located: bool,
    call_fallback: bool,
    synthetic_where: bool,
) -> SqlStatementFileFacts {
    if call_fallback {
        extract_sql_statement_facts_with_policy(
            sql,
            false,
            Some(positions),
            SqlLocationDemand::Full,
            StatementPolicySources {
                synthetic_fragment_where: synthetic_where,
                complete_recovered_selects_only: true,
                ..Default::default()
            },
            false,
        )
    } else if located {
        extract_sql_variant_statement_facts(sql, false, positions)
    } else {
        extract_sql_statement_facts_with_recovered_placeholders(sql, false, positions)
    }
}

fn prefix_positions(positions: &[(u32, u32)], prefix: &str) -> Vec<(u32, u32)> {
    let prefix_lines = prefix.matches('\n').count() as u32;
    let prefix_width = prefix
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count() as u32;
    positions
        .iter()
        .map(|(line, column)| {
            (
                line + prefix_lines,
                column + if *line == 1 { prefix_width } else { 0 },
            )
        })
        .collect()
}

fn starts_with_boolean_connector(text: &str) -> bool {
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::keywords::Keyword;
    use sqlparser::tokenizer::Token;
    crate::codebase::postgres::parse::operator_boundary::tokenize(&PostgreSqlDialect {}, text)
        .ok()
        .and_then(|tokens| tokens.into_iter().find(|token| !matches!(token, Token::Whitespace(_))))
        .is_some_and(|token| matches!(token, Token::Word(word) if matches!(word.keyword, Keyword::AND | Keyword::OR)))
}

/// Whether `text` begins with a clause that closes a query, as a word: `LIMIT 5`, not `limit_at`.
pub(super) fn starts_with_clause(text: &str, located: bool) -> bool {
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::keywords::Keyword;
    use sqlparser::tokenizer::Token;
    let Ok(tokens) =
        crate::codebase::postgres::parse::operator_boundary::tokenize(&PostgreSqlDialect {}, text)
    else {
        return false;
    };
    let mut tokens = tokens
        .iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)));
    match tokens.next() {
        Some(Token::Word(word)) if matches!(word.keyword, Keyword::GROUP | Keyword::ORDER) => {
            matches!(tokens.next(), Some(Token::Word(word)) if word.keyword == Keyword::BY)
        }
        Some(Token::Word(word)) => {
            located && matches!(word.keyword, Keyword::WHERE | Keyword::FROM)
                || matches!(
                    word.keyword,
                    Keyword::HAVING | Keyword::LIMIT | Keyword::OFFSET | Keyword::FETCH
                )
        }
        _ => false,
    }
}
