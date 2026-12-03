use super::{label, word};
use sqlparser::tokenizer::{Token, Word};

pub(super) fn unlabeled<'a>(code: &'a [&'a Token]) -> &'a [&'a Token] {
    split(code).1
}

pub(super) fn split<'a>(code: &'a [&'a Token]) -> (Option<String>, &'a [&'a Token]) {
    if let [Token::ShiftLeft, tok @ Token::Word(name), Token::ShiftRight, rest @ ..] = code {
        // PostgreSQL permits opening labels on blocks and loops, not IF or SQL actions.
        if label(tok)
            && rest.first().is_some_and(|token| {
                ["BEGIN", "DECLARE", "FOR", "WHILE", "FOREACH", "LOOP"]
                    .iter()
                    .any(|kind| word(token, kind))
            })
        {
            return (Some(normalize(name)), rest);
        }
    }
    (None, code)
}

pub(super) fn closing_name(token: &Token) -> Option<String> {
    match token {
        Token::Word(name) if label(token) => Some(normalize(name)),
        _ => None,
    }
}

fn normalize(name: &Word) -> String {
    if name.quote_style.is_some() {
        name.value.clone()
    } else {
        name.value.to_ascii_lowercase()
    }
}

pub(super) fn ending(code: &[&Token]) -> bool {
    match code {
        [] => true,
        [kind] => ["IF", "LOOP", "CASE"].iter().any(|name| word(kind, name)) || identifier(kind),
        [kind, name] => word(kind, "LOOP") && identifier(name),
        _ => false,
    }
}

pub(super) fn identifier(token: &Token) -> bool {
    label(token)
}
