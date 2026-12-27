use no_mistakes_metrics::duplication::{DuplicationTokenKind as Kind, SourceToken, TokenEncoder};
use ruff_python_ast::visitor::{walk_keyword, walk_pattern_keyword, walk_stmt, Visitor};
use ruff_python_ast::{
    helpers::is_docstring_stmt, token::TokenKind, Keyword, ModModule, PatternKeyword, Stmt,
};
use ruff_text_size::{Ranged, TextRange, TextSize};
use std::collections::BTreeSet;

#[derive(Default)]
struct Projection {
    excluded: Vec<TextRange>,
    labels: BTreeSet<TextSize>,
}

impl<'a> Visitor<'a> for Projection {
    fn visit_keyword(&mut self, keyword: &'a Keyword) {
        if let Some(label) = &keyword.arg {
            self.labels.insert(label.start());
        }
        walk_keyword(self, keyword);
    }

    fn visit_pattern_keyword(&mut self, keyword: &'a PatternKeyword) {
        self.labels.insert(keyword.attr.start());
        walk_pattern_keyword(self, keyword);
    }

    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if matches!(stmt, Stmt::Import(_) | Stmt::ImportFrom(_)) || is_docstring_stmt(stmt) {
            self.excluded.push(stmt.range());
        } else {
            walk_stmt(self, stmt);
        }
    }
}

/// The shared Ruff module owns syntax and statement boundaries. Project its
/// source with Ruff's lexer, retaining suite structure but not indentation width.
pub(super) fn collect(module: &ModModule, source: &str) -> Vec<SourceToken> {
    let mut projection = Projection::default();
    projection.visit_body(&module.body);
    let mut excluded = projection.excluded.into_iter().peekable();
    let encoder = TokenEncoder::new(source);
    let mut lexer = ruff_python_parser::lexer::lex(source, ruff_python_parser::Mode::Module);
    let mut tokens = Vec::new();
    let mut after_dot = false;
    let mut before_dedent = 0;
    loop {
        let token = lexer.next_token();
        if token == TokenKind::EndOfFile {
            break;
        }
        if token.is_trivia() {
            continue;
        }
        let range = lexer.current_range();
        while excluded
            .peek()
            .is_some_and(|item| item.end() <= range.start())
        {
            excluded.next();
        }
        if let Some(item) = excluded.peek().filter(|item| item.contains(range.start())) {
            if range.start() == item.start() {
                tokens.push(encoder.boundary(item.start().to_u32(), item.end().to_u32()));
            }
            continue;
        }
        if token != TokenKind::Dedent {
            before_dedent = tokens.len();
        }
        let text = &source[range];
        let (kind, value) = match token {
            TokenKind::Identifier => (Kind::Identifier, text),
            TokenKind::Indent => (Kind::Other, "<indent>"),
            TokenKind::Dedent => (Kind::Other, "<dedent>"),
            TokenKind::Newline => (Kind::Other, "\n"),
            _ => (Kind::Other, text),
        };
        tokens.push(encoder.encode(
            kind,
            value,
            range.start().to_u32(),
            range.end().to_u32(),
            after_dot
                || (token == TokenKind::Identifier && projection.labels.contains(&range.start())),
        ));
        after_dot = token == TokenKind::Dot;
    }
    // Closing a suite at EOF adds no source line or matching code.
    tokens.truncate(before_dedent + 1);
    tokens
}
