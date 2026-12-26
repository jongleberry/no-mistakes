//! Continue where sqlparser's PostgreSQL function options stop. Attributes
//! without a public field remain in the original statement SQL.
use super::{Keyword as K, Parser, ParserError, Token};
use sqlparser::ast::{
    CreateFunctionBody, Expr, FunctionBehavior, FunctionCalledOnNull, FunctionDefinitionSetParam,
    FunctionParallel, FunctionSecurity, FunctionSetValue, Statement, Value,
};

pub(super) fn parse(p: &mut Parser<'_>, procedure: bool) -> Result<Statement, ParserError> {
    p.next_token();
    let mut statement = p.parse_create()?;
    let Statement::CreateFunction(function) = &mut statement else {
        return Ok(statement);
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut seen_transform = false;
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
            invalid |= seen_transform;
            seen_transform = true;
            p.next_token();
            p.parse_comma_separated(|p| {
                p.expect_keywords(&[K::FOR, K::TYPE])?;
                p.parse_data_type()
            })?;
        } else if p.parse_keywords(&[K::EXTERNAL, K::SECURITY]) || p.parse_keyword(K::SECURITY) {
            let security = match p.expect_one_of_keywords(&[K::INVOKER, K::DEFINER])? {
                K::INVOKER => FunctionSecurity::Invoker,
                _ => FunctionSecurity::Definer,
            };
            set_once(&mut function.security, security, &mut invalid);
        } else if p.parse_keyword(K::LANGUAGE) {
            set_once(&mut function.language, p.parse_identifier()?, &mut invalid);
        } else if let Some(kw) = p.parse_one_of_keywords(&[K::IMMUTABLE, K::STABLE, K::VOLATILE]) {
            let behavior = match kw {
                K::IMMUTABLE => FunctionBehavior::Immutable,
                K::STABLE => FunctionBehavior::Stable,
                _ => FunctionBehavior::Volatile,
            };
            set_once(&mut function.behavior, behavior, &mut invalid);
        } else if p.parse_keywords(&[K::CALLED, K::ON, K::NULL, K::INPUT]) {
            set_once(
                &mut function.called_on_null,
                FunctionCalledOnNull::CalledOnNullInput,
                &mut invalid,
            );
        } else if p.parse_keywords(&[K::RETURNS, K::NULL, K::ON, K::NULL, K::INPUT]) {
            set_once(
                &mut function.called_on_null,
                FunctionCalledOnNull::ReturnsNullOnNullInput,
                &mut invalid,
            );
        } else if p.parse_keyword(K::STRICT) {
            set_once(
                &mut function.called_on_null,
                FunctionCalledOnNull::Strict,
                &mut invalid,
            );
        } else if p.parse_keyword(K::PARALLEL) {
            let parallel = match p.expect_one_of_keywords(&[K::SAFE, K::RESTRICTED, K::UNSAFE])? {
                K::SAFE => FunctionParallel::Safe,
                K::RESTRICTED => FunctionParallel::Restricted,
                _ => FunctionParallel::Unsafe,
            };
            set_once(&mut function.parallel, parallel, &mut invalid);
        } else if p.parse_keyword(K::SET) {
            function.set_params.push(set_param(p)?);
        } else if p.parse_keyword(K::AS) {
            let body = CreateFunctionBody::AsBeforeOptions {
                body: literal(p)?,
                link_symbol: if p.consume_token(&Token::Comma) {
                    Some(literal(p)?)
                } else {
                    None
                },
            };
            set_once(&mut function.function_body, body, &mut invalid);
        } else if p.parse_keyword(K::RETURN) {
            invalid |= procedure;
            set_once(
                &mut function.function_body,
                CreateFunctionBody::Return(p.parse_expr()?),
                &mut invalid,
            );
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

fn set_once<T>(slot: &mut Option<T>, value: T, invalid: &mut bool) {
    if slot.is_some() {
        *invalid = true;
    } else {
        *slot = Some(value);
    }
}

fn set_param(p: &mut Parser<'_>) -> Result<FunctionDefinitionSetParam, ParserError> {
    let name = p.parse_object_name(false)?;
    let value = if p.parse_keywords(&[K::FROM, K::CURRENT]) {
        FunctionSetValue::FromCurrent
    } else {
        if !p.consume_token(&Token::Eq) && !p.parse_keyword(K::TO) {
            return p.expected_ref("= or TO", p.peek_token_ref());
        }
        if p.parse_keyword(K::DEFAULT) {
            FunctionSetValue::Default
        } else {
            FunctionSetValue::Values(p.parse_comma_separated(Parser::parse_expr)?)
        }
    };
    Ok(FunctionDefinitionSetParam { name, value })
}

fn literal(p: &mut Parser<'_>) -> Result<Expr, ParserError> {
    let value = p.parse_value()?;
    if !matches!(
        value.value,
        Value::DollarQuotedString(_)
            | Value::SingleQuotedString(_)
            | Value::EscapedStringLiteral(_)
            | Value::UnicodeStringLiteral(_)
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
