use super::vite_bindings::resolve_ref;
use oxc_ast::ast::{CallExpression, Expression, ImportDeclaration, Program};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Scoping;

pub(super) fn is_remix_require_call(call: &CallExpression<'_>) -> bool {
    call.callee.is_specific_id("require")
        && call
            .arguments
            .first()
            .and_then(|a| a.as_expression())
            .is_some_and(|e| {
                matches!(
                    e.get_inner_expression(),
                    Expression::StringLiteral(s) if s.value.as_str() == Some("@remix-run/dev")
                )
            })
}

pub(super) fn is_unshadowed_remix_require_call(
    call: &CallExpression<'_>,
    scoping: &Scoping,
) -> bool {
    is_remix_require_call(call)
        && matches!(
            call.callee.get_inner_expression(),
            Expression::Identifier(req) if resolve_ref(scoping, req).is_none()
        )
}

pub(super) fn is_unshadowed_remix_require(expr: &Expression<'_>, scoping: &Scoping) -> bool {
    matches!(
        expr.get_inner_expression(),
        Expression::CallExpression(call) if is_unshadowed_remix_require_call(call, scoping)
    )
}

pub(super) fn is_remix_require_plugin(expr: &Expression<'_>, scoping: &Scoping) -> bool {
    match expr.get_inner_expression() {
        Expression::StaticMemberExpression(m) => {
            m.property.name == "vitePlugin" && is_unshadowed_remix_require(&m.object, scoping)
        }
        Expression::ComputedMemberExpression(m) => {
            matches!(
                m.expression.get_inner_expression(),
                Expression::StringLiteral(s) if s.value.as_str() == Some("vitePlugin")
            ) && is_unshadowed_remix_require(&m.object, scoping)
        }
        _ => false,
    }
}

struct RemixFinder<'a> {
    scoping: Option<&'a Scoping>,
    found: bool,
}

impl<'a> Visit<'a> for RemixFinder<'_> {
    fn visit_import_declaration(&mut self, i: &ImportDeclaration<'a>) {
        if self.scoping.is_none()
            && !i.import_kind.is_type()
            && i.source.value.as_str() == Some("@remix-run/dev")
        {
            self.found = true;
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let matched = match self.scoping {
            Some(scoping) => is_unshadowed_remix_require_call(call, scoping),
            None => is_remix_require_call(call),
        };
        if matched {
            self.found = true;
            return;
        }
        walk::walk_call_expression(self, call);
    }
}

pub(super) fn has_remix_import(program: &Program<'_>) -> bool {
    let mut finder = RemixFinder {
        scoping: None,
        found: false,
    };
    finder.visit_program(program);
    finder.found
}

pub(super) fn has_unshadowed_remix_require(program: &Program<'_>, scoping: &Scoping) -> bool {
    let mut finder = RemixFinder {
        scoping: Some(scoping),
        found: false,
    };
    finder.visit_program(program);
    finder.found
}
