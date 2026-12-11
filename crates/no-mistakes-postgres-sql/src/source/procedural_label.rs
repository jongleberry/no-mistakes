use super::plpgsql_label_word;
use sqlparser::tokenizer::{Token, Word};

pub(crate) fn plpgsql_opening_label<'a>(
    mut tokens: impl Iterator<Item = &'a Token>,
) -> Option<&'a Word> {
    let Token::ShiftLeft = tokens.next()? else {
        return None;
    };
    let (Token::Word(name), Token::ShiftRight, Token::Word(kind)) =
        (tokens.next()?, tokens.next()?, tokens.next()?)
    else {
        return None;
    };
    // PostgreSQL permits labels on blocks and loops.
    (plpgsql_label_word(name)
        && kind.quote_style.is_none()
        && ["BEGIN", "DECLARE", "FOR", "WHILE", "FOREACH", "LOOP"]
            .iter()
            .any(|keyword| kind.value.eq_ignore_ascii_case(keyword)))
    .then_some(name)
}
