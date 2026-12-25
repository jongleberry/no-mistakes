use sqlparser::ast::Statement;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn statement_hash(statement: &Statement, statement_tokens: &[TokenWithSpan]) -> String {
    let tokens = if uses_statement_tokens(statement_tokens) {
        statement_tokens
    } else {
        &[]
    };
    crate::parse::fingerprint_text::hash_tokens(tokens, &statement.to_string())
}

fn uses_statement_tokens(tokens: &[TokenWithSpan]) -> bool {
    let mut saw_semi = false;
    let mut first = true;
    for token in tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_) | Token::EOF))
    {
        if first {
            first = false;
            if let Token::Word(word) = &token.token {
                if word.quote_style.is_none()
                    && [
                        "DO", "BEGIN", "IF", "FOR", "WHILE", "LOOP", "PERFORM", "RETURN",
                    ]
                    .iter()
                    .any(|kw| word.value.eq_ignore_ascii_case(kw))
                {
                    return false;
                }
            }
        } else if token.token == Token::SemiColon {
            saw_semi = true;
        } else if saw_semi {
            return false;
        }
    }
    !first
}
