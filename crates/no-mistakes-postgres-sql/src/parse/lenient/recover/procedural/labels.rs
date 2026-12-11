use super::label;
use sqlparser::tokenizer::{Token, Word};

pub(super) fn unlabeled<'a>(code: &'a [&'a Token]) -> &'a [&'a Token] {
    split(code).1
}

pub(super) fn split<'a>(code: &'a [&'a Token]) -> (Option<String>, &'a [&'a Token]) {
    if let Some(name) = crate::source::plpgsql_opening_label(code.iter().copied()) {
        return (Some(normalize(name)), &code[3..]);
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
    crate::source::stored_plpgsql_label(&name.value, name.quote_style.is_some())
}

pub(super) fn identifier(token: &Token) -> bool {
    label(token)
}
