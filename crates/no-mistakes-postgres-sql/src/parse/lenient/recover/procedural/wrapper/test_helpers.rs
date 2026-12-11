use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(in super::super) fn complete_wrapper(tokens: &[TokenWithSpan]) -> bool {
    complete_with_header_scans(tokens, || {})
}

pub(in super::super) fn complete_with_header_scans(
    tokens: &[TokenWithSpan],
    header_scanned: impl FnMut(),
) -> bool {
    let code: Vec<_> = tokens
        .iter()
        .map(|item| &item.token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    super::walk(&code, header_scanned, |_, _| {})
}
