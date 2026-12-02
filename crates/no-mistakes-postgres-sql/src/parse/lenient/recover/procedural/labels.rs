use super::word;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Token;

pub(super) fn unlabeled<'a>(code: &'a [&'a Token]) -> &'a [&'a Token] {
    if let [Token::ShiftLeft, Token::Word(_), Token::ShiftRight, rest @ ..] = code {
        // PostgreSQL permits opening labels on blocks and loops, not IF or SQL actions.
        if rest.first().is_some_and(|token| {
            ["BEGIN", "DECLARE", "FOR", "WHILE", "FOREACH", "LOOP"]
                .iter()
                .any(|kind| word(token, kind))
        }) {
            return rest;
        }
    }
    code
}

pub(super) fn ending(code: &[&Token]) -> bool {
    match code {
        [] => true,
        [kind] => ["IF", "LOOP", "CASE"].iter().any(|name| word(kind, name)) || label(kind),
        [kind, name] => word(kind, "LOOP") && label(name),
        _ => false,
    }
}

fn label(token: &Token) -> bool {
    matches!(token, Token::Word(word) if word.quote_style.is_some() || word.keyword == Keyword::NoKeyword)
}
