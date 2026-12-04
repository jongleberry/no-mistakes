use super::{summary::Query, ExecutorAccess};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Tokenizer};
use std::sync::LazyLock;

static TRANSACTION_END: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)\b(?:commit|rollback|end|abort|prepare)\b").expect("valid pattern")
});

pub(super) fn may_end_transaction(sql: &str) -> bool {
    // PREPARE TRANSACTION is covered by the parse-failure fallback on sqlparser 0.64.
    TRANSACTION_END.is_match(sql)
        && no_mistakes_postgres_sql::parse_postgres_sql(sql).map_or(true, |statements| {
            statements.iter().any(|statement| {
                matches!(
                    statement,
                    Statement::Commit { .. }
                        | Statement::Rollback {
                            savepoint: None,
                            ..
                        }
                )
            })
        })
}

pub(in crate::embedded::walk) fn ends_standalone_transaction(sql: &str) -> bool {
    TRANSACTION_END.is_match(sql)
        && no_mistakes_postgres_sql::parse_postgres_sql(sql).map_or_else(
            |_| standalone_prepare_transaction(sql),
            |statements| {
                matches!(
                    statements.as_slice(),
                    [Statement::Commit { .. }]
                        | [Statement::Rollback {
                            savepoint: None,
                            ..
                        }]
                )
            },
        )
}

fn standalone_prepare_transaction(sql: &str) -> bool {
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize() else {
        return false;
    };
    let mut tokens = tokens
        .iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)));
    matches!(tokens.next(), Some(Token::Word(word)) if word.keyword == Keyword::PREPARE)
        && matches!(tokens.next(), Some(Token::Word(word)) if word.keyword == Keyword::TRANSACTION)
        && matches!(
            tokens.next(),
            Some(
                Token::SingleQuotedString(_)
                    | Token::EscapedStringLiteral(_)
                    | Token::DollarQuotedString(_)
            )
        )
        && tokens.all(|token| matches!(token, Token::SemiColon))
}

pub(super) fn summarize(call: &CallExpression<'_>, params: &[&str], source: &str) -> Option<Query> {
    if call.arguments.len() > 2 {
        return None;
    }
    let access = if matches!(
        unwrap_ts_wrappers(&call.callee),
        Expression::StaticMemberExpression(_)
    ) {
        ExecutorAccess::Object
    } else {
        ExecutorAccess::Callable
    };
    let receiver = match unwrap_ts_wrappers(&call.callee) {
        Expression::StaticMemberExpression(member)
            if member.property.name == "query" && !member.optional =>
        {
            unwrap_ts_wrappers(&member.object)
        }
        receiver => receiver,
    };
    let Expression::Identifier(id) = receiver else {
        return None;
    };
    let executor = params.iter().position(|param| *param == id.name.as_str())?;
    let sql = unwrap_ts_wrappers(call.arguments.first()?.as_expression()?);
    if !matches!(sql, Expression::StringLiteral(_))
        && !matches!(sql, Expression::TemplateLiteral(template) if template.expressions.is_empty())
    {
        return None;
    }
    let sql = crate::embedded::sql_text(sql)?;
    let parameters = match call.arguments.get(1) {
        None => Vec::new(),
        Some(argument) => {
            let Expression::ArrayExpression(array) = unwrap_ts_wrappers(argument.as_expression()?)
            else {
                return None;
            };
            array
                .elements
                .iter()
                .map(|element| super::parameters::binding(element.as_expression()?, params))
                .collect::<Option<Vec<_>>>()?
        }
    };
    Some(super::summary::Query {
        executor,
        option_property: None,
        condition: None,
        access,
        parameters,
        span: (call.span.start, call.span.end),
        ends_transaction: may_end_transaction(&sql),
        sql,
        line: no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
            source,
            call.span.start as usize,
        ),
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
