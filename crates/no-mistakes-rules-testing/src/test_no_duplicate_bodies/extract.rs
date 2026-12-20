use super::registrations::{registration, Registration};
use no_mistakes_ts_facts::ast::{js_literal, template_quasi_text, Token, TokenKind};
use oxc_ast::{
    ast::{Argument, ArrowFunctionBody, Directive, Expression, Statement},
    AstKind,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::{GetSpan, Span};
use rustc_hash::{FxHashMap, FxHasher};
use std::{
    hash::{Hash, Hasher},
    mem::discriminant,
};

#[derive(Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(super) struct Segment {
    pub(super) tokens: Vec<u8>,
    pub(super) syntax: Vec<u64>,
}

pub struct TestBody {
    pub line: usize,
    pub(super) column: usize,
    pub(super) title: Option<String>,
    pub(super) suite: Option<u32>,
    pub(super) segments: Vec<Segment>,
    pub(super) expression: bool,
}

pub fn collect(semantic: &Semantic<'_>, source: &str, tokens: &[Token]) -> Vec<TestBody> {
    let mut suites = FxHashMap::default();
    let mut tests = Vec::new();
    let line_ends = js_line_breaks(source)
        .map(|(_, end)| end)
        .collect::<Vec<_>>();
    for (node_id, node) in semantic.nodes().iter_enumerated() {
        let AstKind::CallExpression(call) = node.kind() else {
            continue;
        };
        let Some((registration, callback)) = registration(semantic, call) else {
            continue;
        };
        if registration != Registration::Test {
            let suite = (registration == Registration::Suite).then_some(call.span.start);
            suites.insert(callback.span().start, suite);
            continue;
        }
        let Ok(suite) = enclosing_suite(semantic, node_id, &suites) else {
            continue;
        };
        let (body, expression) = match callback {
            Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => (Some(body.as_ref()), None),
                body => (None, body.as_expression()),
            },
            Expression::FunctionExpression(function) => (function.body.as_deref(), None),
            _ => continue,
        };
        let segments = if let Some(body) = body {
            body.directives
                .iter()
                .map(|directive| {
                    segment(source, tokens, directive.span, |shape| {
                        shape.visit_directive(directive);
                    })
                })
                .chain(body.statements.iter().map(|statement| {
                    segment(source, tokens, statement.span(), |shape| {
                        shape.visit_statement(statement);
                    })
                }))
                .collect::<Vec<_>>()
        } else if let Some(expression) = expression {
            vec![segment(source, tokens, expression.span(), |shape| {
                shape.visit_expression(expression);
            })]
        } else {
            continue;
        };
        if segments.is_empty() {
            continue;
        }
        let line_index = line_ends.partition_point(|offset| *offset <= call.span.start as usize);
        let line_start = line_index
            .checked_sub(1)
            .map_or(0, |previous| line_ends[previous]);
        let column = source[line_start..call.span.start as usize].chars().count() + 1;
        tests.push(TestBody {
            line: line_index + 1,
            column,
            title: call.arguments.first().and_then(|title| match title {
                Argument::StringLiteral(literal) => Some(js_literal(literal).into_owned()),
                Argument::TemplateLiteral(title) if title.expressions.is_empty() => title
                    .quasis
                    .first()
                    .map(|quasi| template_quasi_text(quasi).into_owned()),
                _ => None,
            }),
            suite,
            segments,
            expression: expression.is_some(),
        });
    }
    tests
}

fn enclosing_suite(
    semantic: &Semantic<'_>,
    node: NodeId,
    suites: &FxHashMap<u32, Option<u32>>,
) -> Result<Option<u32>, ()> {
    let mut nearest = None;
    for ancestor in semantic.nodes().ancestor_kinds(node) {
        let start = match ancestor {
            AstKind::ArrowFunctionExpression(callback) => callback.span.start,
            AstKind::Function(callback) => callback.span.start,
            _ => continue,
        };
        if let Some(suite) = suites.get(&start) {
            let suite = suite.ok_or(())?;
            nearest.get_or_insert(suite);
        }
    }
    Ok(nearest)
}

#[derive(Default)]
struct Shape {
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

fn segment(source: &str, tokens: &[Token], span: Span, visit: impl FnOnce(&mut Shape)) -> Segment {
    let mut shape = Shape::default();
    visit(&mut shape);
    shape.statement_ends.sort_unstable();
    let start = tokens.partition_point(|token| token.start() < span.start);
    let mut normalized = Vec::new();
    for token in tokens[start..]
        .iter()
        .take_while(|token| token.end() <= span.end && token.start() < span.end)
    {
        if token.kind() == TokenKind::Semicolon
            && shape.statement_ends.binary_search(&token.end()).is_ok()
        {
            continue;
        }
        let value = &source.as_bytes()[token.start() as usize..token.end() as usize];
        // Length prefixes preserve token boundaries and literal bytes.
        normalized.extend_from_slice(&(token.end() - token.start()).to_le_bytes());
        normalized.extend_from_slice(value);
    }
    Segment {
        tokens: normalized,
        syntax: shape.nodes,
    }
}

fn js_line_breaks(source: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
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
