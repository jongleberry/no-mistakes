use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn normalize_symmetric(tokens: &mut Vec<TokenWithSpan>) -> bool {
    let mut previous = Keyword::NoKeyword;
    let mut modifier = false;
    let mut valid = true;
    tokens.retain(|token| {
        let keyword = match &token.token {
            Token::Word(word) if word.quote_style.is_none() => word.keyword,
            _ => Keyword::NoKeyword,
        };
        if modifier && matches!(keyword, Keyword::SYMMETRIC | Keyword::ASYMMETRIC) {
            valid = false;
        }
        modifier = previous == Keyword::BETWEEN && keyword == Keyword::SYMMETRIC;
        previous = keyword;
        !modifier
    });
    valid
}
