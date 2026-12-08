use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan, Word};

pub(super) fn is_candidate(first: &TokenWithSpan, second: &TokenWithSpan) -> bool {
    super::word(first, "SET")
        && (super::word(second, "SCHEMA")
            || super::word(second, "LOCAL")
            || super::word(second, "SESSION"))
}

/// PostgreSQL treats `SET [LOCAL|SESSION] SCHEMA '<name>'` as an alias for
/// `SET [LOCAL|SESSION] search_path TO '<name>'`.
pub(super) fn rewrite(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    if !super::word(code.first()?, "SET") {
        return None;
    }
    let (modifier, schema_idx) = match code.get(1) {
        Some(token) if super::word(token, "LOCAL") || super::word(token, "SESSION") => {
            (Some(token.clone()), 2)
        }
        _ => (None, 1),
    };
    if code.len() != schema_idx + 2 || !super::word(code.get(schema_idx)?, "SCHEMA") {
        return None;
    }
    let value = code.get(schema_idx + 1)?;
    if !matches!(
        value.token,
        Token::SingleQuotedString(_)
            | Token::EscapedStringLiteral(_)
            | Token::DollarQuotedString(_)
    ) {
        return None;
    }
    let span = code[schema_idx].span;
    let mut out = Vec::with_capacity(code.len() + 1);
    out.push(code[0].clone());
    if let Some(modifier) = modifier {
        out.push(modifier);
    }
    out.push(TokenWithSpan::new(
        Token::Word(Word {
            value: "search_path".to_owned(),
            quote_style: None,
            keyword: Keyword::NoKeyword,
        }),
        span,
    ));
    out.push(TokenWithSpan::new(Token::make_keyword("TO"), span));
    out.push(value.clone());
    Some(out)
}
