use ra_ap_rustc_lexer::{tokenize, FrontmatterAllowed, TokenKind};

pub(crate) fn mask_rust_lifetimes(source: &str) -> String {
    let mut code = source.as_bytes().to_vec();
    let mut start = 0;
    for token in tokenize(source, FrontmatterAllowed::No) {
        if matches!(
            token.kind,
            TokenKind::Lifetime { .. } | TokenKind::RawLifetime | TokenKind::UnknownPrefixLifetime
        ) {
            code[start] = b' ';
        }
        start += token.len as usize;
    }
    String::from_utf8(code).expect("Rust lifetime mask preserves UTF-8")
}
