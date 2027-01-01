use super::native;
use ruff_python_ast::{token::TokenKind, Stmt};
use ruff_text_size::{Ranged, TextRange};

/// Lex the whole source once so indentation and multi-line literals have the
/// same context as in the shared syntax tree. Each statement selects its slice.
pub(super) struct Tokens(Vec<(TokenKind, TextRange)>);

impl Tokens {
    pub(super) fn new(source: &str) -> Self {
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
