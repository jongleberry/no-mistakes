use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer, Whitespace};

pub(super) fn has_reason(source: &str, line: usize, directive: &str) -> bool {
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, source).tokenize_with_location() else {
        return false;
    };
    let preceding = line.saturating_sub(1) as u64;
    let preceding_has_sql = tokens.iter().any(|token| {
        !matches!(token.token, Token::Whitespace(_))
            && token.span.start.line <= preceding
            && preceding <= token.span.end.line
    });
    tokens.iter().any(|token| {
        let token_line = token.span.start.line;
        (token_line == line as u64 || (token_line == preceding && !preceding_has_sql))
            && matches!(&token.token,
                Token::Whitespace(Whitespace::SingleLineComment { comment, prefix }) if prefix == "--"
                    && comment.trim().strip_prefix(directive)
                        .and_then(|rest| rest.strip_prefix(':'))
                        .is_some_and(|reason| !reason.trim().is_empty()))
    })
}
