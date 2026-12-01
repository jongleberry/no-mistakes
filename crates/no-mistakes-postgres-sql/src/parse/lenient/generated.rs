use super::{keyword_of, next_non_ws, skip_balanced_parens, skip_ws};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan, Word};

pub(super) enum Mode {
    Replace(usize),
    Insert(usize),
}

fn edits(tokens: &[Token]) -> Vec<Mode> {
    let mut edits = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if keyword_of(token) != Some(Keyword::GENERATED) {
            continue;
        }
        let Some(after_expr) = skip_generated_always_as_expr(tokens, index) else {
            continue;
        };
        let index = next_non_ws(tokens, after_expr).unwrap_or(tokens.len());
        match tokens.get(index).and_then(keyword_of) {
            Some(Keyword::VIRTUAL) => edits.push(Mode::Replace(index)),
            Some(Keyword::STORED) => {}
            _ => edits.push(Mode::Insert(index)),
        }
    }
    edits
}

pub(super) fn rewrite(tokens: &mut Vec<Token>) {
    for edit in edits(tokens).into_iter().rev() {
        apply(tokens, edit);
    }
}

pub(super) fn apply(tokens: &mut Vec<Token>, edit: Mode) {
    match edit {
        Mode::Replace(index) => set_stored(&mut tokens[index]),
        Mode::Insert(index) => tokens.insert(index, stored_token()),
    }
}

pub(crate) fn rewrite_located(tokens: &mut Vec<TokenWithSpan>) {
    if !tokens
        .iter()
        .any(|token| keyword_of(&token.token) == Some(Keyword::GENERATED))
    {
        return;
    }
    let plain: Vec<_> = tokens.iter().map(|token| token.token.clone()).collect();
    for edit in edits(&plain).into_iter().rev() {
        match edit {
            Mode::Replace(index) => set_stored(&mut tokens[index].token),
            Mode::Insert(index) => {
                let span = tokens[index - 1].span;
                tokens.insert(
                    index,
                    TokenWithSpan {
                        token: stored_token(),
                        span,
                    },
                );
            }
        }
    }
}

pub(super) fn skip_generated_always_as_expr(
    tokens: &[Token],
    generated_at: usize,
) -> Option<usize> {
    let always_at = skip_ws(tokens, generated_at + 1);
    if keyword_of(tokens.get(always_at)?) != Some(Keyword::ALWAYS) {
        return None;
    }
    let as_at = skip_ws(tokens, always_at + 1);
    if keyword_of(tokens.get(as_at)?) != Some(Keyword::AS) {
        return None;
    }
    let open_at = skip_ws(tokens, as_at + 1);
    if !matches!(tokens.get(open_at)?, Token::LParen) {
        return None;
    }
    skip_balanced_parens(tokens, open_at)
}

pub(super) fn set_stored(token: &mut Token) {
    if let Token::Word(word) = token {
        word.value = "STORED".to_string();
        word.keyword = Keyword::STORED;
    }
}

pub(super) fn stored_token() -> Token {
    Token::Word(Word {
        value: "STORED".to_string(),
        quote_style: None,
        keyword: Keyword::STORED,
    })
}
