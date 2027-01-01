use super::registrations::{registration, Registration};
use no_mistakes_ts_facts::ast::{js_literal, template_quasi_text, Token};
use oxc_ast::{
    ast::{Argument, ArrowFunctionBody, Expression},
    AstKind,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;
use rustc_hash::FxHashMap;

mod segment;
use segment::{extend_bounds, js_line_breaks, segment};

pub use no_mistakes_testing_engine::test_no_duplicate_bodies::{Segment, TestBody, TestSpan};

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
        let (segments, bounds, fallback) = if let Some(body) = body {
            let mut bounds = None;
            let mut segments = Vec::with_capacity(body.directives.len() + body.statements.len());
            for d in &body.directives {
                let (seg, span) = segment(source, tokens, d.span, |s| s.visit_directive(d));
                extend_bounds(&mut bounds, span);
                segments.push(seg);
            }
            for st in &body.statements {
                let (seg, span) = segment(source, tokens, st.span(), |s| s.visit_statement(st));
                extend_bounds(&mut bounds, span);
                segments.push(seg);
            }
            (segments, bounds, (body.span.start, body.span.end))
        } else if let Some(expression) = expression {
            let (seg, bounds) = segment(source, tokens, expression.span(), |s| {
                s.visit_expression(expression);
            });
            (
                vec![seg],
                bounds,
                (expression.span().start, expression.span().end),
            )
        } else {
            continue;
        };
        if segments.is_empty() {
            continue;
        }
        let outer_end = match semantic.nodes().parent_kind(node_id) {
            AstKind::ExpressionStatement(stmt) => stmt.span.end,
            _ => call.span.end,
        };
        let (body_start, body_end) = bounds.unwrap_or(fallback);
        let line_index = line_ends.partition_point(|offset| *offset <= call.span.start as usize);
        let line_start = line_index
            .checked_sub(1)
            .map_or(0, |previous| line_ends[previous]);
        let column = source[line_start..call.span.start as usize].chars().count() + 1;
        tests.push(TestBody {
            collecting_classes: Vec::new(),
            line: line_index + 1,
            column,
            span: TestSpan {
                outer_start: call.span.start,
                outer_end,
                body_start,
                body_end,
            },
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
