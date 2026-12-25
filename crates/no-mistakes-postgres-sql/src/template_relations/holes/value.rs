//! Whether an interpolation stands where one value fits.
use super::words;
use sqlparser::tokenizer::Token;

/// Words after which an interpolation is one value or one name.
const VALUE_AFTER: &[&str] = &[
    "all",
    "and",
    "any",
    "as",
    "between",
    "by",
    "case",
    "distinct",
    "else",
    "except",
    "exists",
    "for",
    "from",
    "having",
    "ilike",
    "in",
    "intersect",
    "interval",
    "into",
    "is",
    "join",
    "like",
    "limit",
    "not",
    "offset",
    "on",
    "only",
    "or",
    "returning",
    "select",
    "set",
    "table",
    "then",
    "to",
    "union",
    "update",
    "using",
    "values",
    "when",
    "where",
    "with",
];
/// Words that begin a statement, so what precedes them is SQL, not a value.
const STATEMENT_AFTER: &[&str] = &["delete", "insert", "select", "update", "with"];

fn wildcard(tokens: &[Token]) -> bool {
    match tokens.iter().rev().nth(1) {
        None | Some(Token::Comma | Token::Period | Token::LParen) => true,
        Some(Token::Word(word)) => matches!(
            word.value.to_ascii_lowercase().as_str(),
            "select" | "distinct" | "all" | "returning"
        ),
        _ => false,
    }
}

/// `AT TIME ZONE` takes one value. The type `timestamp with time zone` ends in
/// the same words and takes none.
fn at_time_zone(tokens: &[Token]) -> bool {
    let is = |token: &Token, word: &str| {
        matches!(token, Token::Word(found)
        if found.quote_style.is_none() && found.value.eq_ignore_ascii_case(word))
    };
    matches!(tokens, [.., at, time, zone]
        if is(at, "at") && is(time, "time") && is(zone, "zone"))
}

pub(in crate::template_relations) fn takes_value(before: &str, after: &str) -> bool {
    let (tokens, inside_quotes) = words(before);
    inside_quotes || after.starts_with('.') || fits_value(&tokens, words(after).0.first())
}

/// Whether one value fits after `tokens`, with `next` behind it.
pub(in crate::template_relations) fn fits_value(tokens: &[Token], next: Option<&Token>) -> bool {
    match tokens.last() {
        None | Some(Token::SemiColon) => !matches!(next, Some(Token::Word(word))
            if STATEMENT_AFTER.contains(&word.value.to_ascii_lowercase().as_str())),
        Some(Token::Word(word)) => {
            word.quote_style.is_none()
                && (VALUE_AFTER.contains(&word.value.to_ascii_lowercase().as_str())
                    || at_time_zone(tokens))
        }
        Some(Token::RParen | Token::RBracket | Token::Number(..)) => false,
        Some(
            Token::SingleQuotedString(_)
            | Token::NationalStringLiteral(_)
            | Token::EscapedStringLiteral(_)
            | Token::DollarQuotedString(_)
            | Token::HexStringLiteral(_)
            | Token::Placeholder(_),
        ) => false,
        // `SELECT *` is a whole list, unlike the `*` of a product.
        Some(Token::Mul) => !wildcard(tokens),
        Some(_) => true,
    }
}
