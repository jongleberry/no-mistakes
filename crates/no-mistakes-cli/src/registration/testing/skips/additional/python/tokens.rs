use super::native;
use ruff_python_ast::{token::TokenKind, Stmt};
use ruff_text_size::{Ranged, TextRange};

/// Lex the whole source once so indentation and multi-line literals have the
/// same context as in the shared syntax tree. Each statement selects its slice.
pub(super) struct Tokens(Vec<(TokenKind, TextRange)>);

#[cfg(test)]
pub(super) static LEX_COUNT: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

impl Tokens {
    pub(super) fn new(source: &str) -> Self {
        #[cfg(test)]
        LEX_COUNT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut lexer = ruff_python_parser::lexer::lex(source, ruff_python_parser::Mode::Module);
        let mut items = Vec::new();
        loop {
            let kind = lexer.next_token();
            if kind == TokenKind::EndOfFile {
                return Self(items);
            }
            if !kind.is_trivia() && kind != TokenKind::Semi {
                items.push((kind, lexer.current_range()));
            }
        }
    }

    pub(super) fn statement(&self, stmt: &Stmt, source: &str) -> native::Statement {
        let start = self
            .0
            .partition_point(|(_, range)| range.end() <= stmt.start());
        let items = self.0[start..]
            .iter()
            .take_while(|(_, range)| range.start() < stmt.end());
        native::Statement::python(items.map(|&(kind, range)| {
            // Retain suite transitions and logical newlines, independent of width or CRLF.
            let text = match kind {
                TokenKind::Indent | TokenKind::Dedent | TokenKind::Newline => "",
                _ => &source[range],
            };
            (kind, text)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::{collect, Bases};
    use super::LEX_COUNT;
    use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
    use std::path::PathBuf;
    use std::sync::atomic::Ordering;
    use std::sync::Arc;

    #[test]
    fn lazy_tokens_skip_unused_files() {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let repo_root = manifest
            .parent()
            .and_then(|p| p.parent())
            .expect("workspace root");
        let root = no_mistakes_invocation::RepoPath::resolve_os_path(
            repo_root,
            "test-cases/rules/test-no-skips/python-lazy-tokens",
        );
        let files = vec![root.join("helpers.py"), root.join("test_example.py")];
        let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));

        LEX_COUNT.store(0, Ordering::SeqCst);
        let skip_bases = Bases::new(&root, &files, &sources, &[], false);
        assert_eq!(LEX_COUNT.load(Ordering::SeqCst), 0);
        let skip_cases = collect(&skip_bases, &files[1], &sources).expect("test_example.py");
        assert!(skip_cases.bodies.is_empty());
        assert_eq!(skip_cases.skips.len(), 1);

        LEX_COUNT.store(0, Ordering::SeqCst);
        let body_bases = Bases::new(&root, &files, &sources, &[], true);
        assert_eq!(LEX_COUNT.load(Ordering::SeqCst), 1);
        let body_cases = collect(&body_bases, &files[1], &sources).expect("test_example.py");
        assert_eq!(body_cases.bodies.len(), 2);
        assert_eq!(body_cases.skips.len(), 1);
    }
}
