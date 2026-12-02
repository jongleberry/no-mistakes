use super::{control_end, next, word, Token};

pub(super) fn skip_empty_declarations(tokens: &[Token], at: usize) -> usize {
    if tokens.get(at).is_some_and(|token| word(token, "DECLARE")) {
        let tail = next(tokens, at + 1);
        if tokens.get(tail).is_some_and(|token| word(token, "BEGIN")) {
            return tail;
        }
    }
    at
}

pub(super) fn start(tokens: &[Token], at: usize) -> Option<usize> {
    let first = tokens.get(at)?;
    let when = if word(first, "CASE") || word(first, "EXCEPTION") {
        control_end(tokens, at + 1, "WHEN")?
    } else {
        word(first, "WHEN").then_some(at)?
    };
    control_end(tokens, when + 1, "THEN").map(|then| next(tokens, then + 1))
}
