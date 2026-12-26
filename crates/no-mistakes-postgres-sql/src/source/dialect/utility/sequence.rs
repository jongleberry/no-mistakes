use sqlparser::{
    keywords::Keyword as K,
    parser::{Parser, ParserError},
    tokenizer::Token,
};

pub(super) fn parse(p: &mut Parser<'_>) -> Result<(), ParserError> {
    let _ = p.parse_keywords(&[K::IF, K::EXISTS]);
    super::name(p)?;
    if p.parse_keywords(&[K::OWNER, K::TO]) {
        return p.parse_owner().map(|_| ());
    }
    if p.parse_keywords(&[K::RENAME, K::TO]) || p.parse_keywords(&[K::SET, K::SCHEMA]) {
        return p.parse_identifier().map(|_| ());
    }
    if p.parse_keyword(K::SET) {
        return p
            .expect_one_of_keywords(&[K::LOGGED, K::UNLOGGED])
            .map(|_| ());
    }
    loop {
        if p.parse_keyword(K::AS) {
            p.parse_data_type()?;
        } else if p.parse_keyword(K::INCREMENT) {
            let _ = p.parse_keyword(K::BY);
            super::number(p)?;
        } else if p.parse_keyword(K::START) {
            let _ = p.parse_keyword(K::WITH);
            super::number(p)?;
        } else if p.parse_keyword(K::RESTART) {
            if p.parse_keyword(K::WITH)
                || matches!(
                    p.peek_token_ref().token,
                    Token::Number(..) | Token::Minus | Token::Plus
                )
            {
                super::number(p)?;
            }
        } else if p
            .parse_one_of_keywords(&[K::CACHE, K::MINVALUE, K::MAXVALUE])
            .is_some()
        {
            super::number(p)?;
        } else if p.parse_keyword(K::NO) {
            p.expect_one_of_keywords(&[K::MINVALUE, K::MAXVALUE, K::CYCLE])?;
        } else if p.parse_keywords(&[K::OWNED, K::BY]) {
            if !p.parse_keyword(K::NONE) {
                super::name(p)?;
            }
        } else if !p.parse_keyword(K::CYCLE) {
            return p.expected("ALTER SEQUENCE option", p.peek_token());
        }
        if matches!(p.peek_token_ref().token, Token::EOF | Token::SemiColon) {
            return Ok(());
        }
    }
}
