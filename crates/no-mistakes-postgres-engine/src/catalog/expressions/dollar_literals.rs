use no_mistakes_postgres_sql::erased_visit_mut::VisitMutErased;
use sqlparser::ast::{Expr, VisitorMut};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer, TokenizerError};
use std::ops::ControlFlow;

pub(super) fn normalize(sql: &str) -> Option<String> {
    let tokens = match tokenize(sql) {
        Ok(tokens) => tokens?,
        Err(_) => return Some(sql.to_owned()),
    };
    let mut output = String::with_capacity(sql.len());
    let mut after_period = false;
    for token in tokens
        .into_iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
    {
        let period = matches!(token, Token::Period);
        if !output.is_empty() && !after_period && !period {
            output.push(' ');
        }
        match token {
            Token::Word(word) if word.quote_style.is_none() => {
                output.extend(word.value.chars().flat_map(char::to_lowercase));
            }
            other => output.push_str(&other.to_string()),
        }
        after_period = period;
    }
    Some(output)
}

pub(super) fn strip_column_qualifiers(sql: &str) -> Option<String> {
    match tokenize(sql) {
        Ok(tokens) => tokens?,
        Err(_) => return Some(sql.to_owned()),
    };
    Some(super::parse_postgres_expression(sql).map_or_else(
        || sql.to_owned(),
        |mut expression| {
            let _ = expression.visit_mut_erased(&mut UnqualifyColumns);
            super::normalize_sql_display(&expression.to_string())
        },
    ))
}

// Preserve the source when tokenization fails. Folding case inside an unrecognized
// literal could make a different index expression compare equal.
fn tokenize(sql: &str) -> Result<Option<Vec<Token>>, TokenizerError> {
    if !sql.contains('$') {
        return Ok(None);
    }
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .with_unescape(false)
        .tokenize()?;
    Ok(tokens
        .iter()
        .any(|token| matches!(token, Token::DollarQuotedString(_)))
        .then_some(tokens))
}

struct UnqualifyColumns;

impl VisitorMut for UnqualifyColumns {
    type Break = ();

    fn pre_visit_expr(&mut self, expression: &mut Expr) -> ControlFlow<()> {
        if let Expr::CompoundIdentifier(parts) = expression {
            *expression = Expr::Identifier(parts.last().expect("compound identifier").clone());
        }
        ControlFlow::Continue(())
    }
}
