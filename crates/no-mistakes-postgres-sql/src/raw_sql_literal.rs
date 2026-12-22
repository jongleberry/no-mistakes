//! Decide whether a literal string or template text parses as PostgreSQL statements.
use crate::parse::PreparedSql;
use sqlparser::ast::{Expr, FunctionArguments, Query, Select, SelectItem, SetExpr, Statement};
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};

/// Returns `true` when `text` parses strictly as one or more PostgreSQL statements,
/// excluding non-PostgreSQL `sqlparser` dialect forms and single bare words without
/// SQL punctuation or comments.
pub fn text_parses_as_sql_statements(text: &str) -> bool {
    let prepared = PreparedSql::new(text);
    let Ok(statements) = prepared.parse() else {
        return false;
    };
    if statements.is_empty() || is_single_bare_token(prepared.tokens()) {
        return false;
    }
    statements.iter().any(is_valid_postgres_statement)
}

fn is_single_bare_token(tokens: &[TokenWithSpan]) -> bool {
    let mut code_tokens = 0usize;
    let mut has_comment = false;
    for token in tokens {
        match &token.token {
            Token::Whitespace(
                Whitespace::SingleLineComment { .. } | Whitespace::MultiLineComment(_),
            ) => has_comment = true,
            Token::Whitespace(_) => {}
            _ => {
                code_tokens += 1;
                if code_tokens > 1 {
                    return false;
                }
            }
        }
    }
    code_tokens <= 1 && !has_comment
}

fn is_valid_postgres_statement(statement: &Statement) -> bool {
    match statement {
        Statement::Query(query) => !is_fromless_identifier_select(query),
        Statement::ShowVariable { variable } => !variable.is_empty(),
        Statement::ExplainTable { .. } | Statement::Load { .. } => false,
        Statement::Call(function) => !matches!(function.args, FunctionArguments::None),
        _ => true,
    }
}

fn is_fromless_identifier_select(query: &Query) -> bool {
    if query.with.is_some()
        || query.order_by.is_some()
        || query.limit_clause.is_some()
        || query.fetch.is_some()
        || !query.locks.is_empty()
    {
        return false;
    }
    let SetExpr::Select(select) = query.body.as_ref() else {
        return false;
    };
    is_fromless_identifier_select_body(select)
}

fn is_fromless_identifier_select_body(select: &Select) -> bool {
    if !select.from.is_empty()
        || select.selection.is_some()
        || select.having.is_some()
        || select.qualify.is_some()
        || !select.lateral_views.is_empty()
        || !select.cluster_by.is_empty()
        || !select.distribute_by.is_empty()
        || !select.sort_by.is_empty()
        || !select.named_window.is_empty()
        || select.into.is_some()
    {
        return false;
    }
    !select.projection.is_empty()
        && select.projection.iter().all(|item| match item {
            SelectItem::UnnamedExpr(expr)
            | SelectItem::ExprWithAlias { expr, .. }
            | SelectItem::ExprWithAliases { expr, .. } => {
                matches!(expr, Expr::Identifier(_) | Expr::CompoundIdentifier(_))
            }
            SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(_, _) => true,
        })
}

#[cfg(test)]
mod tests;
