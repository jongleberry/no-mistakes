use super::Lexeme;
use sqlparser::tokenizer::{Span, Token};
use std::fmt::Write;

pub(super) fn normalize_scope(tokens: &[Lexeme<'_>], span: Span) -> String {
    let mut start = tokens.partition_point(|token| token.at() < span.start);
    if start > 0 && tokens[start - 1].word("perform") {
        start -= 1;
    }
    let end = tokens
        .partition_point(|token| token.at() < span.end)
        .max(start);
    normalize(&tokens[start..end])
}

pub(super) fn normalize(tokens: &[Lexeme<'_>]) -> String {
    let mut normalized = String::new();
    for token in tokens {
        let lexeme = match token.token() {
            Token::Word(word) if word.quote_style.is_none() => word.value.to_ascii_lowercase(),
            other => other.to_string(),
        };
        let normalized_line_ends;
        let lexeme = if !matches!(
            token.token(),
            Token::EscapedStringLiteral(_) | Token::Word(_)
        ) && lexeme.contains("\r\n")
        {
            normalized_line_ends = lexeme.replace("\r\n", "\n");
            &normalized_line_ends
        } else {
            &lexeme
        };
        write!(normalized, "{}:{lexeme}", lexeme.len()).expect("writing to a string succeeds");
    }
    normalized
}
