use sqlparser::tokenizer::{Location, Token, TokenWithSpan};
use std::sync::Arc;

pub(in crate::codebase::postgres::prepared) fn for_schema<'source>(
    tokens: &'source [TokenWithSpan],
    recovered: &'source [Option<Arc<[TokenWithSpan]>>],
    locations: Option<&[Location]>,
) -> Vec<&'source [TokenWithSpan]> {
    if !recovered.is_empty() {
        return recovered
            .iter()
            .map(|source| source.as_deref().unwrap_or_default())
            .collect();
    }

    // The parser reports rewritten statement starts in the original token coordinates.
    let mut remaining = tokens;
    let mut heads = locations.unwrap_or_default().iter().peekable();
    let mut sources = Vec::with_capacity(heads.len());
    while let Some(head) = heads.next() {
        let start = remaining
            .iter()
            .take_while(|token| token.span.start < *head)
            .count();
        remaining = &remaining[start..];
        let end = heads.peek().map_or(remaining.len(), |next| {
            remaining
                .iter()
                .take_while(|token| token.span.start < **next)
                .count()
        });
        let (slice, tail) = remaining.split_at(end);
        remaining = tail;
        let trailing = slice
            .iter()
            .rev()
            .take_while(|token| {
                matches!(
                    token.token,
                    Token::Whitespace(_) | Token::SemiColon | Token::EOF
                )
            })
            .count();
        sources.push(&slice[..slice.len() - trailing]);
    }
    sources
}
