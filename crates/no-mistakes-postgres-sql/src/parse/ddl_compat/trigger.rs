use super::word;
use sqlparser::ast::{Expr, UnaryOperator, Value};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn rewrite(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    let (open, _) = parse_arguments(code)?;
    let rewritten: Vec<_> = code[..=open].iter().chain(code.last()).cloned().collect();
    let mut check =
        Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(rewritten.clone());
    check.parse_statement().ok()?;
    (check.peek_token().token == Token::EOF).then_some(rewritten)
}

pub(crate) fn arguments(tokens: &[TokenWithSpan]) -> Option<Vec<String>> {
    let code: Vec<_> = tokens
        .iter()
        .filter(|token| {
            !matches!(
                token.token,
                Token::Whitespace(_) | Token::SemiColon | Token::EOF
            )
        })
        .cloned()
        .collect();
    parse_arguments(&code).map(|(_, arguments)| arguments)
}

fn parse_arguments(code: &[TokenWithSpan]) -> Option<(usize, Vec<String>)> {
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(code.to_vec());
    if !parser.parse_keyword(Keyword::CREATE) {
        return None;
    }
    let _ = parser.parse_keywords(&[Keyword::OR, Keyword::REPLACE]);
    let _ = parser.parse_keyword(Keyword::CONSTRAINT);
    if !parser.parse_keyword(Keyword::TRIGGER) {
        return None;
    }
    let at = code.windows(2).position(|pair| {
        word(&pair[0], "EXECUTE") && (word(&pair[1], "FUNCTION") || word(&pair[1], "PROCEDURE"))
    })? + 2;
    let mut args =
        Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(code[at..].to_vec());
    args.parse_object_name(false).ok()?;
    args.expect_token(&Token::LParen).ok()?;
    let arguments = if args.consume_token(&Token::RParen) {
        return None;
    } else {
        let values = args.parse_comma_separated(Parser::parse_expr).ok()?;
        args.expect_token(&Token::RParen).ok()?;
        values
            .into_iter()
            .map(argument)
            .collect::<Option<Vec<_>>>()?
    };
    super::expect_end(&mut args).ok()?;
    let open = code[at..]
        .iter()
        .position(|token| token.token == Token::LParen)?
        + at;
    Some((open, arguments))
}

fn argument(expr: Expr) -> Option<String> {
    match expr {
        Expr::Identifier(name) => Some(crate::idents::ident_key(&name)),
        Expr::Value(value) => match value.value {
            Value::Number(number, _) => Some(number.to_string()),
            Value::Boolean(value) => Some(value.to_string()),
            value => value.into_string(),
        },
        Expr::UnaryOp {
            op: UnaryOperator::Minus,
            expr,
        } => match *expr {
            Expr::Value(value) if matches!(value.value, Value::Number(..)) => {
                Some(format!("-{value}"))
            }
            _ => None,
        },
        _ => None,
    }
}
