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
    let mut brackets = 0_usize;
    let mut previous: Option<&Token> = None;
    let mut index = 0;
    while let Some(token) = tokens.get(index) {
        index += 1;
        let start = match &token.token {
            Token::Whitespace(_) => continue,
            Token::LBracket => {
                brackets += 1;
                None
            }
            Token::RBracket => {
                brackets = brackets.saturating_sub(1);
                None
            }
            Token::AtSign => Some(token.span.start),
            // `a[lo:hi]` is an array slice, not a parameter called `hi`.
            Token::Colon if brackets == 0 || !previous.is_some_and(ends_operand) => {
                Some(token.span.start)
            }
            // The tokenizer joins `>=@min` into one operator. PostgreSQL has
            // no `>=@`, so the parameter starts at the `@`.
            Token::CustomBinaryOperator(operator) if ends_in_marker(operator) => Some(Location {
                line: token.span.end.line,
                column: token.span.end.column - 1,
            }),
            _ => None,
        };
        previous = Some(&token.token);
        let Some(start) = start else {
            continue;
        };
        let Some(mut name) = tokens.get(index).and_then(name_part) else {
            continue;
        };
        let mut end = tokens[index].span.end;
        previous = Some(&tokens[index].token);
        index += 1;
        // A dot is part of the name: `@p.id` is one parameter.
        while let Some([dot, next]) = tokens.get(index..index + 2) {
            let Some(part) = name_part(next).filter(|_| dot.token == Token::Period) else {
                break;
            };
            name.push('.');
            name.push_str(&part);
            end = next.span.end;
            index += 2;
        }
        found.push(Candidate { start, end, name });
    }
    found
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
        Token::Number(..) | Token::SingleQuotedString(_) | Token::RParen | Token::RBracket => true,
        _ => false,
    }
}
