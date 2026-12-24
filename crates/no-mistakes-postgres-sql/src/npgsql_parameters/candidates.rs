//! Which tokens count as an Npgsql named parameter.

use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};

/// `start` to `end` is the marker and the name.
pub(super) struct Candidate {
    pub(super) start: Location,
    pub(super) end: Location,
    pub(super) name: String,
}

pub(super) fn candidates(tokens: &[TokenWithSpan]) -> Vec<Candidate> {
    let mut found = Vec::new();
    // For each open `[`, whether it indexes a value, as in `tags[:n]`.
    let mut subscripts = Vec::new();
    // Whether the token before this one ends a value. A marker after a value
    // is an operator or a separator: `geom @box`, `json_object('k':v)`.
    let mut operand = false;
    let mut index = 0;
    while let Some(token) = tokens.get(index) {
        index += 1;
        let start = match &token.token {
            Token::Whitespace(_) => continue,
            Token::LBracket => {
                subscripts.push(operand);
                None
            }
            Token::RBracket => {
                subscripts.pop();
                None
            }
            Token::AtSign if !operand => Some(token.span.start),
            // In a subscript, a colon separates the bounds of a slice.
            Token::Colon if !operand && subscripts.last() != Some(&true) => Some(token.span.start),
            // The tokenizer joins `>=@min` into one operator. PostgreSQL has
            // no `>=@`, so the parameter starts at the `@`.
            Token::CustomBinaryOperator(operator) if ends_in_marker(operator) => Some(Location {
                line: token.span.end.line,
                column: token.span.end.column - 1,
            }),
            _ => None,
        };
        operand = ends_operand(&token.token);
        let Some(start) = start else {
            continue;
        };
        let Some(name) = tokens.get(index).and_then(name_part) else {
            continue;
        };
        // `@abs(x)` and `@t.amount` apply the absolute value operator.
        if matches!(
            next_significant(&tokens[index + 1..]),
            Some(Token::LParen | Token::Period)
        ) {
            continue;
        }
        let end = tokens[index].span.end;
        operand = true;
        index += 1;
        found.push(Candidate { start, end, name });
    }
    found
}

fn next_significant(tokens: &[TokenWithSpan]) -> Option<&Token> {
    tokens
        .iter()
        .map(|token| &token.token)
        .find(|token| !matches!(token, Token::Whitespace(_)))
}

/// The token right after a marker, when it can be a parameter name.
fn name_part(token: &TokenWithSpan) -> Option<String> {
    let Token::Word(word) = &token.token else {
        return None;
    };
    let first = word.value.chars().next()?;
    (word.quote_style.is_none()
        && (first.is_alphabetic() || first == '_')
        && word
            .value
            .chars()
            .all(|character| character.is_alphanumeric() || character == '_'))
    .then(|| word.value.clone())
}

/// `<@`, `@@` and `^@` are real operators; so is anything that starts with `@`.
fn ends_in_marker(operator: &str) -> bool {
    operator
        .strip_suffix('@')
        .is_some_and(|before| !before.starts_with('@') && !before.ends_with(['@', '<', '^']))
}

fn ends_operand(token: &Token) -> bool {
    match token {
        Token::Word(word) => word.quote_style.is_some() || word.keyword == Keyword::NoKeyword,
        Token::Number(..)
        | Token::Placeholder(_)
        | Token::SingleQuotedString(_)
        | Token::EscapedStringLiteral(_)
        | Token::NationalStringLiteral(_)
        | Token::UnicodeStringLiteral(_)
        | Token::DollarQuotedString(_)
        | Token::RParen
        | Token::RBracket => true,
        _ => false,
    }
}
