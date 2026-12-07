use super::{keyword_of, ForValues, Keyword, Parser, Token};

pub(super) fn hash_bound(parser: &mut Parser) -> Option<ForValues> {
    if parser.next_token().token != Token::LParen {
        return None;
    }
    let mut modulus = None;
    let mut remainder = None;
    if !hash_option(parser, &mut modulus, &mut remainder)
        || parser.next_token().token != Token::Comma
        || !hash_option(parser, &mut modulus, &mut remainder)
        || parser.next_token().token != Token::RParen
    {
        return None;
    }
    let modulus = modulus?;
    let remainder = remainder?;
    (remainder < modulus).then_some(ForValues::With { modulus, remainder })
}

fn hash_option(
    parser: &mut Parser,
    modulus: &mut Option<u64>,
    remainder: &mut Option<u64>,
) -> bool {
    match keyword_of(&parser.next_token().token) {
        Some(Keyword::MODULUS) if modulus.is_none() => {
            *modulus = positive_integer(parser.next_token().token);
            modulus.is_some()
        }
        Some(Keyword::REMAINDER) if remainder.is_none() => {
            *remainder = nonnegative_integer(parser.next_token().token);
            remainder.is_some()
        }
        _ => false,
    }
}

fn positive_integer(token: Token) -> Option<u64> {
    nonnegative_integer(token).filter(|value| *value > 0)
}

fn nonnegative_integer(token: Token) -> Option<u64> {
    match token {
        Token::Number(raw, _) => crate::numeric_literal::integer(&raw)
            .ok()
            .filter(|value| i32::try_from(*value).is_ok()),
        _ => None,
    }
}
