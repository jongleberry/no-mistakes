use no_mistakes_testing_engine::test_no_duplicate_bodies::Segment;
use no_mistakes_ts_facts::ast::{Token, TokenKind};
use oxc_ast::{
    ast::{Directive, Statement},
    AstKind,
};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};
use rustc_hash::FxHasher;
use std::{
    hash::{Hash, Hasher},
    mem::discriminant,
};

#[derive(Default)]
pub(super) struct Shape {
    nodes: Vec<u64>,
    statement_ends: Vec<u32>,
}

impl<'a> Visit<'a> for Shape {
    fn visit_statement(&mut self, statement: &Statement<'a>) {
        if !matches!(statement, Statement::EmptyStatement(_)) {
            self.statement_ends.push(statement.span().end);
        }
        oxc_ast_visit::walk::walk_statement(self, statement);
    }

    fn visit_directive(&mut self, directive: &Directive<'a>) {
        self.statement_ends.push(directive.span.end);
        oxc_ast_visit::walk::walk_directive(self, directive);
    }

    fn enter_node(&mut self, kind: AstKind<'a>) {
        // Discriminants carry the node type without retaining the AST.
        let mut hash = FxHasher::default();
        discriminant(&kind).hash(&mut hash);
        self.nodes.push(hash.finish());
    }
}

pub(super) fn extend_bounds(bounds: &mut Option<(u32, u32)>, next: Option<(u32, u32)>) {
    if let Some((start, end)) = next {
        *bounds = Some(bounds.map_or((start, end), |(s, e)| (s.min(start), e.max(end))));
    }
}

pub(super) fn segment(
    source: &str,
    tokens: &[Token],
    span: Span,
    visit: impl FnOnce(&mut Shape),
) -> (Segment, Option<(u32, u32)>) {
    let mut shape = Shape::default();
    visit(&mut shape);
    shape.statement_ends.sort_unstable();
    let start = tokens.partition_point(|token| token.start() < span.start);
    let mut normalized = Vec::new();
    let mut bounds = None;
    for token in tokens[start..]
        .iter()
        .take_while(|token| token.end() <= span.end && token.start() < span.end)
    {
        if token.kind() == TokenKind::Semicolon
            && shape.statement_ends.binary_search(&token.end()).is_ok()
        {
            continue;
        }
        extend_bounds(&mut bounds, Some((token.start(), token.end())));
        let value = &source.as_bytes()[token.start() as usize..token.end() as usize];
        // Length prefixes preserve token boundaries and literal bytes.
        normalized.extend_from_slice(&(token.end() - token.start()).to_le_bytes());
        normalized.extend_from_slice(value);
    }
    (
        Segment {
            tokens: normalized,
            syntax: shape.nodes,
        },
        bounds,
    )
}

pub(super) fn js_line_breaks(source: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    source
        .match_indices(['\n', '\r', '\u{2028}', '\u{2029}'])
        .filter_map(move |(start, terminator)| {
            let end = start + terminator.len();
            match terminator {
                "\r" if source.as_bytes().get(end) == Some(&b'\n') => None,
                "\n" if start > 0 && source.as_bytes()[start - 1] == b'\r' => {
                    Some((start - 1, end))
                }
                _ => Some((start, end)),
            }
        })
}
