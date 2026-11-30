use super::creators::Creator;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, TokenWithSpan, Tokenizer, Whitespace};

pub(super) fn tokenize(source: &str) -> Vec<TokenWithSpan> {
    Tokenizer::new(&PostgreSqlDialect {}, source)
        .tokenize_with_location()
        .unwrap_or_default()
}

pub(super) fn has_reason(tokens: &[TokenWithSpan], creator: Creator<'_>, directive: &str) -> bool {
    let line = creator.line;
    let preceding = line.saturating_sub(1) as u64;
    let preceding_has_sql = tokens.iter().any(|token| {
        !matches!(token.token, Token::Whitespace(_))
            && token.span.start.line <= preceding
            && preceding <= token.span.end.line
    });
    tokens.iter().any(|token| {
        let token_line = token.span.start.line;
        ((creator.last_on_line && token_line == line as u64)
            || (creator.first_on_line && token_line == preceding && !preceding_has_sql))
            && matches!(&token.token,
                Token::Whitespace(Whitespace::SingleLineComment { comment, prefix }) if prefix == "--"
                    && comment.trim().strip_prefix(directive)
                        .and_then(|rest| rest.strip_prefix(':'))
                        .is_some_and(|reason| !reason.trim().is_empty()))
    })
}
