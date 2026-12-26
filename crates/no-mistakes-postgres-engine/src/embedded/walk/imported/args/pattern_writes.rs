//! Whether a destructuring pattern or its initializer writes anything.

/// Whether anything the pattern evaluates writes: a default or computed key
/// at any depth, since nested patterns evaluate in pattern order interleaved
/// with the reads exactly as the top level does.
pub(super) fn pattern_writey(
    pattern: &oxc_ast::ast::ObjectPattern<'_>,
    visitor: &crate::embedded::walk::ScopeVisitor<'_>,
) -> bool {
    let scan = |expression: &Expression<'_>| contains_mutation(expression, visitor);
    pattern.properties.iter().any(|property| {
        // A computed key evaluates in pattern order too, before the
        // properties after it read, exactly as a default does.
        property.key.as_expression().is_some_and(scan) || binding_writey(&property.value, visitor)
    })
}

fn binding_writey(
    pattern: &oxc_ast::ast::BindingPattern<'_>,
    visitor: &crate::embedded::walk::ScopeVisitor<'_>,
) -> bool {
    use oxc_ast::ast::BindingPattern as Pattern;
    let scan = |expression: &Expression<'_>| contains_mutation(expression, visitor);
    match pattern {
        Pattern::AssignmentPattern(default) => {
            scan(&default.right) || binding_writey(&default.left, visitor)
        }
        Pattern::ObjectPattern(object) => {
            pattern_writey(object, visitor)
                || object
                    .rest
                    .as_ref()
                    .is_some_and(|rest| binding_writey(&rest.argument, visitor))
        }
        Pattern::ArrayPattern(array) => {
            array
                .elements
                .iter()
                .any(|element| match element.as_binding_pattern() {
                    Some(binding) => binding_writey(binding, visitor),
                    None => false,
                })
                || array
                    .rest
                    .as_ref()
                    .is_some_and(|rest| binding_writey(&rest.argument, visitor))
        }
        Pattern::BindingIdentifier(_) => false,
    }
}

use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_ast_visit::{walk, Visit};

/// Whether evaluating the expression may mutate objects the rest of it
/// reads: an explicit write, or a call nothing local proves pure. A
/// member-callee call may mutate its receiver or the objects passed in, as
/// `Object.assign` does; a bare callee the file itself declares is unproven
/// exactly as the escape scan answers, since no sharing edge connects its
/// parameters to the arguments it may mutate. Undeclared bare callees stay
/// out of it: they are the imports the analysis proves pure and the globals
/// no local write can reach, and counting them makes every call a write.
/// The switch-label write scan keeps its own narrower question — its
/// fixtures pin pure member invocations as write-free — so this wrapper
/// belongs to the holder classification alone.
pub(in crate::embedded::walk) fn contains_mutation(
    expression: &Expression<'_>,
    visitor: &crate::embedded::walk::ScopeVisitor<'_>,
) -> bool {
    if crate::embedded::walk::variants::switch::labels::contains_write(expression) {
        return true;
    }
    struct Calls<'c> {
        found: bool,
        visitor: &'c crate::embedded::walk::ScopeVisitor<'c>,
    }
    impl<'a> Visit<'a> for Calls<'_> {
        fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
            match unwrap_ts_wrappers(&call.callee) {
                Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) => {
                    self.found = true;
                }
                // A bare callee the file itself declares is unproven exactly
                // as the escape scan answers: its body may mutate what it
                // receives. An undeclared one is an import or a global — the
                // analyzable helpers — and stays out.
                Expression::Identifier(callee)
                    if self
                        .visitor
                        .declares_locally(callee.name.as_str(), call.span.start) =>
                {
                    self.found = true;
                }
                _ => {}
            }
            walk::walk_call_expression(self, call);
        }

        fn visit_new_expression(&mut self, expression: &oxc_ast::ast::NewExpression<'a>) {
            // A constructor is the same kind of callee: its body may mutate
            // what it is given exactly as a function's may, a bare one when
            // the file declares it, a member one exactly as a member-callee
            // call — no local proof either way exists for it.
            match unwrap_ts_wrappers(&expression.callee) {
                Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) => {
                    self.found = true;
                }
                Expression::Identifier(callee)
                    if self
                        .visitor
                        .declares_locally(callee.name.as_str(), expression.span.start) =>
                {
                    self.found = true;
                }
                _ => {}
            }
            walk::walk_new_expression(self, expression);
        }
    }
    let mut calls = Calls {
        found: false,
        visitor,
    };
    calls.visit_expression(expression);
    calls.found
}
