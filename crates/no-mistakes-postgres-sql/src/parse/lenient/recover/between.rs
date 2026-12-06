use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn normalize_symmetric(tokens: &mut Vec<TokenWithSpan>) -> bool {
    normalize(tokens, true)
}

pub(super) fn normalize_asymmetric(tokens: &mut Vec<TokenWithSpan>) -> bool {
    normalize(tokens, false)
}

fn normalize(tokens: &mut Vec<TokenWithSpan>, allow_symmetric: bool) -> bool {
    let mut previous = Keyword::NoKeyword;
    let mut modifier = false;
    let mut valid = true;
    let mut after_period = false;
    tokens.retain(|token| {
        if matches!(token.token, Token::Whitespace(_)) {
            return true;
        }
        let keyword = match &token.token {
            Token::Word(word) if word.quote_style.is_none() => word.keyword,
            _ => Keyword::NoKeyword,
        };
        if modifier && matches!(keyword, Keyword::SYMMETRIC | Keyword::ASYMMETRIC)
            || !allow_symmetric && previous == Keyword::BETWEEN && keyword == Keyword::SYMMETRIC
        {
            valid = false;
        }
        modifier = previous == Keyword::BETWEEN
            && matches!(keyword, Keyword::SYMMETRIC | Keyword::ASYMMETRIC);
        previous = if after_period {
            Keyword::NoKeyword
        } else {
            keyword
        };
        after_period = matches!(token.token, Token::Period);
        !modifier
    });
    valid
}
