use super::bindings::{Bindings, MAX_DEPTH};
use crate::codebase::ts_source::{static_property_key_name, unwrap_ts_wrappers};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind, Program,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use std::path::Path;

pub(super) fn scan_lines_checked(path: &Path, source: &str) -> (Vec<usize>, bool) {
    let Ok(source_type) = SourceType::from_path(path) else {
        return (Vec::new(), false);
    };
    let allocator = Allocator::default();
    let parsed = crate::ast::parse(path, &allocator, source, source_type);
    (
        collect_lines(source, &parsed.program),
        parsed.diagnostics.is_empty(),
    )
}

fn collect_lines<'a>(source: &'a str, program: &'a Program<'a>) -> Vec<usize> {
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let bindings = Bindings::collect(&semantic);
    let mut visitor = ListenVisitor {
        source,
        bindings: &bindings,
        lines: Vec::new(),
    };
    visitor.visit_program(program);
    visitor.lines.sort_unstable();
    visitor.lines.dedup();
    visitor.lines
}

struct ListenVisitor<'a, 'b> {
    source: &'a str,
    bindings: &'b Bindings<'a, 'b>,
    lines: Vec<usize>,
}

impl<'a> Visit<'a> for ListenVisitor<'a, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.is_ephemeral_listen(call) {
            self.lines
                .push(crate::codebase::ts_source::byte_offset_to_line(
                    self.source,
                    call.span.start as usize,
                ) as usize);
        }
        walk::walk_call_expression(self, call);
    }
}

impl<'a> ListenVisitor<'a, '_> {
    fn is_ephemeral_listen(&self, call: &CallExpression<'a>) -> bool {
        let Some(first) = call.arguments.first() else {
            return false;
        };
        if is_listen_callee(&call.callee) {
            return self.argument_is_ephemeral_port(first);
        }
        self.bindings.is_bun_serve_callee(&call.callee, 0)
            && self.argument_is_ephemeral_port_object(first)
    }

    fn argument_is_ephemeral_port(&self, argument: &Argument<'a>) -> bool {
        argument
            .as_expression()
            .is_some_and(|expr| self.expression_is_ephemeral_port(expr, 0))
    }

    fn argument_is_ephemeral_port_object(&self, argument: &Argument<'a>) -> bool {
        argument
            .as_expression()
            .is_some_and(|expr| self.object_expr_port_is_zero(expr, 0) == Some(true))
    }

    fn expression_is_ephemeral_port(&self, expr: &Expression<'a>, depth: u8) -> bool {
        self.object_expr_port_is_zero(expr, depth) == Some(true)
            || self.expression_is_numeric_zero(expr, depth)
    }

    fn object_expr_port_is_zero(&self, expr: &Expression<'a>, depth: u8) -> Option<bool> {
        if depth >= MAX_DEPTH {
            return None;
        }
        match unwrap_ts_wrappers(expr) {
            Expression::ObjectExpression(object) => self.object_port_is_zero(object, depth + 1),
            Expression::Identifier(ident) => self
                .bindings
                .resolve_init(ident)
                .and_then(|init| self.object_expr_port_is_zero(init, depth + 1)),
            _ => None,
        }
    }

    fn object_port_is_zero(&self, object: &ObjectExpression<'a>, depth: u8) -> Option<bool> {
        if depth >= MAX_DEPTH {
            return None;
        }
        let mut port_is_zero = None;
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    if static_property_key_name(&property.key).as_deref() == Some("port") {
                        port_is_zero =
                            Some(self.expression_is_numeric_zero(&property.value, depth + 1));
                    }
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if let Some(spread_port) =
                        self.object_expr_port_is_zero(&spread.argument, depth + 1)
                    {
                        port_is_zero = Some(spread_port);
                    }
                }
                ObjectPropertyKind::MethodProperty(_) => {}
            }
        }
        port_is_zero
    }

    fn expression_is_numeric_zero(&self, expr: &Expression<'a>, depth: u8) -> bool {
        if depth >= MAX_DEPTH {
            return false;
        }
        let expr = unwrap_signed_zero(unwrap_ts_wrappers(expr));
        if expr.is_number_0() {
            return true;
        }
        let Expression::Identifier(ident) = expr else {
            return false;
        };
        self.bindings
            .resolve_init(ident)
            .is_some_and(|init| self.expression_is_numeric_zero(init, depth + 1))
    }
}

fn is_listen_callee(callee: &Expression<'_>) -> bool {
    member_property_is(callee, "listen").is_some()
}

pub(super) fn member_property_is<'a>(
    callee: &'a Expression<'a>,
    expected: &str,
) -> Option<&'a Expression<'a>> {
    match unwrap_ts_wrappers(callee) {
        Expression::StaticMemberExpression(member) if member.property.name.as_str() == expected => {
            Some(&member.object)
        }
        Expression::ComputedMemberExpression(member) => {
            let matched = match unwrap_ts_wrappers(&member.expression) {
                Expression::StringLiteral(literal) => {
                    crate::ast::js_literal(literal).as_ref() == expected
                }
                Expression::TemplateLiteral(template) => {
                    template.expressions.is_empty()
                        && template
                            .quasis
                            .first()
                            .filter(|quasi| quasi.value.cooked.is_some())
                            .map(|quasi| crate::ast::template_quasi_text(quasi))
                            .is_some_and(|value| value == expected)
                }
                _ => false,
            };
            matched.then_some(&member.object)
        }
        _ => None,
    }
}

fn unwrap_signed_zero<'a>(expr: &'a Expression<'a>) -> &'a Expression<'a> {
    match expr {
        Expression::UnaryExpression(unary) if unary.operator.is_arithmetic() => {
            unwrap_signed_zero(unwrap_ts_wrappers(&unary.argument))
        }
        other => other,
    }
}
