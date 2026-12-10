use crate::ast::{js_literal, module_export_name};
use crate::fx::FxHashMap;
use oxc_ast::{ast::*, AstKind};
use oxc_ast_visit::Visit;
use oxc_parser::Token;
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};
use std::{
    hash::{Hash, Hasher},
    mem::discriminant,
};

#[derive(Eq, Hash, PartialEq)]
pub(super) struct Segment {
    tokens: Vec<u8>,
    syntax: Vec<u64>,
}

pub(crate) struct TestBody {
    pub(super) line: usize,
    pub(super) title: Option<String>,
    pub(super) suite: Option<u32>,
    pub(super) segments: Vec<Segment>,
    pub(super) expression: bool,
}

pub(crate) fn collect(semantic: &Semantic<'_>, source: &str, tokens: &[Token]) -> Vec<TestBody> {
    let mut suites = FxHashMap::default();
    let mut tests = Vec::new();
    let newlines = source
        .match_indices('\n')
        .map(|(offset, _)| offset)
        .collect::<Vec<_>>();
    for (node_id, node) in semantic.nodes().iter_enumerated() {
        let AstKind::CallExpression(call) = node.kind() else {
            continue;
        };
        let Some((registration, callback)) = registration(semantic, call) else {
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
        if registration == Registration::Suite {
            if let Some(body) = body {
                suites.insert(body.span.start, call.span.start);
            }
            continue;
        }
        let segments = if let Some(body) = body {
            body.directives
                .iter()
                .map(|directive| {
                    segment(source, tokens, directive.span, |shape| {
                        shape.visit_directive(directive)
                    })
                })
                .chain(body.statements.iter().map(|statement| {
                    segment(source, tokens, statement.span(), |shape| {
                        shape.visit_statement(statement)
                    })
                }))
                .collect::<Vec<_>>()
        } else if let Some(expression) = expression {
            vec![segment(source, tokens, expression.span(), |shape| {
                shape.visit_expression(expression)
            })]
        } else {
            continue;
        };
        if segments.is_empty() {
            continue;
        }
        let suite = semantic
            .nodes()
            .ancestor_kinds(node_id)
            .find_map(|ancestor| {
                let AstKind::FunctionBody(body) = ancestor else {
                    return None;
                };
                suites.get(&body.span.start).copied()
            });
        tests.push(TestBody {
            line: newlines.partition_point(|offset| *offset < call.span.start as usize) + 1,
            title: call.arguments.first().and_then(|title| match title {
                Argument::StringLiteral(literal) => Some(js_literal(literal).into_owned()),
                _ => None,
            }),
            suite,
            segments,
            expression: expression.is_some(),
        });
    }
    tests
}

#[derive(PartialEq, Eq)]
enum Registration {
    Test,
    Suite,
}

fn registration<'a>(
    semantic: &Semantic<'a>,
    call: &'a CallExpression<'a>,
) -> Option<(Registration, &'a Expression<'a>)> {
    let (callback, args) = call.arguments.split_last()?;
    let callback = callback.as_expression()?;
    let mut callee = &call.callee;
    let mut describe = false;
    while let Expression::StaticMemberExpression(member) = callee {
        match member.property.name.as_str() {
            "only" | "skip" | "concurrent" | "serial" | "parallel" => {}
            "describe" if !describe => describe = true,
            _ => return None,
        }
        callee = &member.object;
    }
    let Expression::Identifier(identifier) = callee else {
        return None;
    };
    let name = binding_name(semantic, identifier)?;
    let registration = match (name.as_ref(), describe) {
        ("test" | "it", false) => Registration::Test,
        ("test", true) | ("describe", false) => Registration::Suite,
        _ => return None,
    };
    (registration == Registration::Suite || args.first()?.as_expression().is_some())
        .then_some((registration, callback))
}

fn binding_name<'a>(
    semantic: &Semantic<'a>,
    identifier: &'a IdentifierReference<'a>,
) -> Option<std::borrow::Cow<'a, str>> {
    let scope = semantic.scoping();
    let Some(symbol) = scope
        .get_reference(identifier.reference_id.get()?)
        .symbol_id()
    else {
        return Some(identifier.name.as_str().into());
    };
    let nodes = semantic.nodes();
    let declaration = scope.symbol_declaration(symbol);
    let AstKind::ImportSpecifier(specifier) = nodes.kind(declaration) else {
        return None;
    };
    let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
        return None;
    };
    if specifier.import_kind.is_type()
        || import.import_kind.is_type()
        || !matches!(
            js_literal(&import.source).as_ref(),
            "vitest" | "@jest/globals" | "@playwright/test" | "node:test"
        )
    {
        return None;
    }
    Some(module_export_name(&specifier.imported))
}

#[derive(Default)]
struct Shape(Vec<u64>);

impl<'a> Visit<'a> for Shape {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        // Discriminants carry the node type without retaining the AST.
        let mut hash = rustc_hash::FxHasher::default();
        discriminant(&kind).hash(&mut hash);
        self.0.push(hash.finish());
    }
}

fn segment(source: &str, tokens: &[Token], span: Span, visit: impl FnOnce(&mut Shape)) -> Segment {
    let mut shape = Shape::default();
    visit(&mut shape);
    let start = tokens.partition_point(|token| token.start() < span.start);
    let mut normalized = Vec::new();
    for token in tokens[start..]
        .iter()
        .take_while(|token| token.end() <= span.end && token.start() < span.end)
    {
        let value = &source.as_bytes()[token.start() as usize..token.end() as usize];
        // Length prefixes preserve token boundaries and literal bytes.
        normalized.extend_from_slice(&(token.end() - token.start()).to_le_bytes());
        normalized.extend_from_slice(value);
    }
    Segment {
        tokens: normalized,
        syntax: shape.0,
    }
}
