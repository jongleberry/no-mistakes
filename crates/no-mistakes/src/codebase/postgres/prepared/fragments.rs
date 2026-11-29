use crate::codebase::postgres::{EmbeddedSqlFileFacts, SqlStatementFileFacts};
use crate::fx::FxHashMap;
use std::collections::HashMap;
use std::sync::Arc;
mod inputs;
mod locations;
pub(crate) struct PreparedSqlFragment {
    pub line: u32,
    pub original_line: u32,
    pub append_site: Option<u32>,
    pub statements: Arc<SqlStatementFileFacts>,
    pub enumerated: bool,
    executor_lines: Vec<u32>,
    pub synthetic_context: bool,
    origin: Option<locations::FragmentOrigin>,
    pub physical_sites: FxHashMap<crate::codebase::postgres::statements::SqlFactSite, usize>,
}

impl PreparedSqlFragment {
    pub(crate) fn is_call_fallback(&self) -> bool {
        !self.executor_lines.is_empty()
    }

    pub(crate) fn suppressed_executor_line(
        &self,
        source: Option<&str>,
        rule: &str,
    ) -> Option<usize> {
        let source = source?;
        let first = *self.executor_lines.first()?;
        self.executor_lines
            .iter()
            .all(|line| {
                crate::codebase::ts_source::matching_disable_directive(source, Some(*line), rule)
                    .is_some()
            })
            .then_some(first as usize)
    }
}

/// Parse each unexecuted recovered builder text once within its projection.
pub(super) fn collect(file: &EmbeddedSqlFileFacts) -> Vec<PreparedSqlFragment> {
    let mut parsed = HashMap::new();
    inputs::collect(file)
        .into_iter()
        .map(|fragment| {
            let call_fallback = !fragment.executor_lines.is_empty();
            let located = fragment.span.is_some() || call_fallback || !fragment.origins.is_empty();
            let key = (
                fragment.sql.to_string(),
                fragment.binds.to_vec(),
                located,
                call_fallback,
            );
            let (statements, sql) = parsed.entry(key).or_insert_with(|| {
                let (facts, sql) =
                    statement_facts(fragment.sql, fragment.binds, located, call_fallback);
                (Arc::new(facts), sql)
            });
            PreparedSqlFragment {
                line: fragment.line,
                original_line: fragment.original_line,
                append_site: fragment.append_site,
                statements: Arc::clone(statements),
                enumerated: fragment.enumerated,
                executor_lines: fragment.executor_lines,
                synthetic_context: sql.len() != fragment.sql.len(),
                origin: fragment.span.map(|span| locations::FragmentOrigin {
                    span,
                    sql: fragment.sql.into(),
                    prefix_size: sql.len() - fragment.sql.len(),
                }),
                physical_sites: locations::collect(
                    statements,
                    sql,
                    fragment.sql,
                    fragment.origins,
                    fragment.origin_start,
                ),
            }
        })
        .collect()
}

fn statement_facts(
    sql: &str,
    recovered_placeholder_positions: &[(u32, u32)],
    located: bool,
    call_fallback: bool,
) -> (SqlStatementFileFacts, String) {
    use crate::codebase::postgres::statements::{
        extract_sql_statement_facts_with_recovered_placeholders,
        extract_sql_variant_statement_facts,
    };
    let extract = if located {
        extract_sql_variant_statement_facts
    } else {
        extract_sql_statement_facts_with_recovered_placeholders
    };
    let direct = extract(sql, false, recovered_placeholder_positions);
    if !direct.parse_failed || !direct.selects.is_empty() {
        return (direct, sql.to_string());
    }
    // Predicate-only fragments retain the legacy synthetic SELECT context.
    let prefix = sql.trim_start();
    let (prefix, wrapper) = if starts_with_boolean_connector(prefix) {
        let prefix = "SELECT 1 WHERE true ";
        (prefix, format!("{prefix}{sql}"))
    } else if starts_with_clause(prefix, located) {
        // A fragment that is only the tail of a query (` ORDER BY id LIMIT 500`).
        let prefix = "SELECT 1 ";
        (prefix, format!("{prefix}{sql}"))
    } else {
        let prefix = "SELECT 1 WHERE ";
        (prefix, format!("{prefix}{sql}"))
    };
    let wrapped_positions = prefix_positions(recovered_placeholder_positions, prefix);
    let facts = if call_fallback && prefix.starts_with("SELECT 1 WHERE ") {
        use crate::codebase::postgres::statement_facts::SqlLocationDemand;
        use crate::codebase::postgres::statements::{
            extract_sql_statement_facts_with_policy, StatementPolicySources,
        };
        extract_sql_statement_facts_with_policy(
            &wrapper,
            false,
            Some(&wrapped_positions),
            SqlLocationDemand::Full,
            StatementPolicySources {
                synthetic_fragment_where: true,
                ..Default::default()
            },
            false,
        )
    } else {
        extract(&wrapper, false, &wrapped_positions)
    };
    (facts, wrapper)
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
fn starts_with_clause(text: &str, located: bool) -> bool {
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
        Some(Token::Word(word)) if word.keyword == Keyword::ORDER => {
            matches!(tokens.next(), Some(Token::Word(word)) if word.keyword == Keyword::BY)
        }
        Some(Token::Word(word)) => {
            located && matches!(word.keyword, Keyword::WHERE | Keyword::FROM)
                || matches!(
                    word.keyword,
                    Keyword::LIMIT | Keyword::OFFSET | Keyword::FETCH
                )
        }
        _ => false,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
