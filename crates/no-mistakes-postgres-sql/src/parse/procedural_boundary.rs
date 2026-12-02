use sqlparser::tokenizer::Token;

pub(crate) fn find<'a>(
    tokens: impl Iterator<Item = (usize, &'a Token)>,
    expected: &str,
) -> Option<usize> {
    let mut depth = 0usize;
    let mut cases = 0usize;
    let mut identifier = false;
    for (at, token) in tokens {
        match token {
            Token::Whitespace(_) => continue,
            Token::LParen | Token::LBracket => depth += 1,
            Token::RParen | Token::RBracket => depth = depth.saturating_sub(1),
            _ if depth > 0 || identifier => {}
            _ if word(token, "CASE") => cases += 1,
            _ if word(token, "END") => cases = cases.saturating_sub(1),
            _ if cases == 0 && word(token, expected) => return Some(at),
            _ => {}
        }
        identifier = matches!(token, Token::Period) || !identifier && word(token, "AS");
    }
    None
}

fn word(token: &Token, expected: &str) -> bool {
    matches!(token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected))
}
