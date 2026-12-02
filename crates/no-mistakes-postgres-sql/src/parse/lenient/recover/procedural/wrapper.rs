use super::super::super::chunks::located_chunks;
use super::{boundary, label, unlabeled, word};
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(in super::super) fn complete(tokens: &[TokenWithSpan]) -> bool {
    let mut began = false;
    let mut declaring = false;
    let mut depth = 0usize;
    for chunk in located_chunks(tokens) {
        let code: Vec<_> = chunk
            .iter()
            .map(|token| &token.token)
            .filter(|token| !matches!(token, Token::Whitespace(_) | Token::SemiColon))
            .collect();
        let mut code = unlabeled(&code);
        let Some(first) = code.first() else {
            continue;
        };
        if began && depth == 0 {
            return false;
        }
        if !began && !word(first, "BEGIN") {
            declaring |= word(first, "DECLARE");
            if declaring {
                continue;
            }
            return false;
        }
        loop {
            code = unlabeled(code);
            let [first, rest @ ..] = code else {
                break;
            };
            if word(first, "BEGIN") {
                began = true;
                depth += 1;
                code = rest;
            } else if word(first, "END")
                && (rest.is_empty()
                    || matches!(rest, [name] if label(name)
                    && !["IF", "LOOP", "CASE"].iter().any(|kind| word(name, kind))))
            {
                depth -= 1;
                break;
            } else {
                code = after_control(code);
            }
        }
    }
    began && depth == 0
}

fn after_control<'a>(code: &'a [&'a Token]) -> &'a [&'a Token] {
    let first = code[0];
    let marker = if ["IF", "ELSIF", "WHEN", "CASE"]
        .iter()
        .any(|kind| word(first, kind))
    {
        "THEN"
    } else if ["FOR", "FOREACH", "WHILE"]
        .iter()
        .any(|kind| word(first, kind))
    {
        "LOOP"
    } else if ["ELSE", "LOOP", "EXCEPTION"]
        .iter()
        .any(|kind| word(first, kind))
    {
        return &code[1..];
    } else {
        return &[];
    };
    boundary(code, marker).map_or(&[], |at| &code[at + 1..])
}
