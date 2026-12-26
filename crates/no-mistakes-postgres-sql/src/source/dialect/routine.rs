//! Continue where sqlparser's PostgreSQL function options stop. Attributes
//! without a public field remain in the original statement SQL.
use super::{Keyword as K, Parser, ParserError, Token};
use sqlparser::ast::{CreateFunctionBody, Expr, FunctionSecurity, Statement, Value};

pub(super) fn parse(p: &mut Parser<'_>, procedure: bool) -> Result<Statement, ParserError> {
    p.next_token();
    let mut statement = p.parse_create()?;
    let Statement::CreateFunction(function) = &mut statement else {
        return Ok(statement);
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut invalid = false;
    loop {
        if let Some(option) = attribute(p) {
            invalid |= procedure || !seen.insert(option);
            match option {
                K::COST | K::ROWS => super::utility::number(p)?,
                K::SUPPORT => super::utility::name(p)?,
                _ => {}
            }
        } else if matches!(&p.peek_token_ref().token, Token::Word(w) if w.quote_style.is_none() && w.value.eq_ignore_ascii_case("TRANSFORM"))
        {
            p.next_token();
            p.parse_comma_separated(|p| {
                p.expect_keywords(&[K::FOR, K::TYPE])?;
                p.parse_data_type()
            })?;
        } else if function.security.is_none()
            && (p.parse_keywords(&[K::EXTERNAL, K::SECURITY]) || p.parse_keyword(K::SECURITY))
        {
            function.security =
                Some(match p.expect_one_of_keywords(&[K::INVOKER, K::DEFINER])? {
                    K::INVOKER => FunctionSecurity::Invoker,
                    _ => FunctionSecurity::Definer,
                });
        } else if function.language.is_none() && p.parse_keyword(K::LANGUAGE) {
            function.language = Some(p.parse_identifier()?);
        } else if function.function_body.is_none() && p.parse_keyword(K::AS) {
            function.function_body = Some(CreateFunctionBody::AsBeforeOptions {
                body: literal(p)?,
                link_symbol: if p.consume_token(&Token::Comma) {
                    Some(literal(p)?)
                } else {
                    None
                },
            });
        } else if function.function_body.is_none() && p.parse_keyword(K::RETURN) {
            function.function_body = Some(CreateFunctionBody::Return(p.parse_expr()?));
        } else {
            break;
        }
    }
    if invalid {
        if p.peek_keyword(K::BEGIN) {
            crate::source::wrappers::atomic::discard(p);
        }
        return Err(ParserError::ParserError(
            "Repeated or disallowed function attribute".into(),
        ));
    }
    Ok(statement)
}

fn literal(p: &mut Parser<'_>) -> Result<Expr, ParserError> {
    let value = p.parse_value()?;
    if !matches!(
        value.value,
        Value::DollarQuotedString(_)
            | Value::SingleQuotedString(_)
            | Value::EscapedStringLiteral(_)
    ) {
        return Err(ParserError::ParserError(
            "expected a quoted function body".into(),
        ));
    }
    Ok(Expr::Value(value))
}
fn attribute(p: &mut Parser<'_>) -> Option<K> {
    if p.parse_keywords(&[K::NOT, K::LEAKPROOF]) {
        return Some(K::LEAKPROOF);
    }
    p.parse_one_of_keywords(&[K::COST, K::ROWS, K::SUPPORT, K::WINDOW, K::LEAKPROOF])
}
