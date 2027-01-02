use no_mistakes_postgres_engine::prepared::rust_sql::call_sites::{self, RustSourceFacts};
use ra_ap_rustc_lexer::{tokenize, FrontmatterAllowed, TokenKind};

/// Comment spans and statement ends from the Rust lexer, so string contents
/// that look like comments are never read as comments.
pub(super) struct Lexed {
    pub(super) comment_spans: Vec<(u32, u32)>,
    pub(super) semicolons: Vec<u32>,
}

pub(super) fn lex(source: &str) -> Lexed {
    let mut lexed = Lexed {
        comment_spans: Vec::new(),
        semicolons: Vec::new(),
    };
    let mut offset = 0u32;
    for token in tokenize(source, FrontmatterAllowed::No) {
        let end = offset + token.len;
        match token.kind {
            TokenKind::LineComment { .. } | TokenKind::BlockComment { .. } => {
                lexed.comment_spans.push((offset, end));
            }
            TokenKind::Semi => lexed.semicolons.push(offset),
            _ => {}
        }
        offset = end;
    }
    lexed
}

pub(super) fn facts(file: &syn::File, semicolons: Vec<u32>) -> RustSourceFacts {
    RustSourceFacts {
        function_scope_changes: call_sites::function_scope_changes(file),
        call_sites: call_sites::call_sites(file),
        semicolons,
        statements: call_sites::statements(file),
        ordering_statements: call_sites::ordering_statements(file),
        block_opens: call_sites::block_opens(file),
        siblings: call_sites::siblings(file),
    }
}

#[cfg(test)]
#[path = "rust_lex_tests.rs"]
mod tests;
