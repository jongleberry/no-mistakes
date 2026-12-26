//! Whether a destructuring pattern or its initializer writes anything.

/// Whether anything the pattern evaluates writes: a default or computed key
/// at any depth, since nested patterns evaluate in pattern order interleaved
/// with the reads exactly as the top level does.
pub(super) fn pattern_writey(pattern: &oxc_ast::ast::ObjectPattern<'_>) -> bool {
    let scan = contains_mutation;
    pattern.properties.iter().any(|property| {
        // A computed key evaluates in pattern order too, before the
        // properties after it read, exactly as a default does.
        property.key.as_expression().is_some_and(|key| scan(key)) || binding_writey(&property.value)
    })
}

fn binding_writey(pattern: &oxc_ast::ast::BindingPattern<'_>) -> bool {
    use oxc_ast::ast::BindingPattern as Pattern;
    let scan = contains_mutation;
    match pattern {
        Pattern::AssignmentPattern(default) => {
            scan(&default.right) || binding_writey(&default.left)
        }
        Pattern::ObjectPattern(object) => pattern_writey(object),
        Pattern::ArrayPattern(array) => {
            array
                .elements
                .iter()
                .any(|element| match element.as_binding_pattern() {
                    Some(binding) => binding_writey(binding),
                    None => false,
                })
        }
        Pattern::BindingIdentifier(_) => false,
    }
}

use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_ast_visit::{walk, Visit};

/// Whether evaluating the expression may mutate objects the rest of it
/// reads: an explicit write, or a member-callee call — nothing local proves
/// whether the receiver or the objects passed in are mutated, so
/// `Object.assign` and its neighbors reorder the reads exactly as an
/// assignment does. Bare callees stay out of it: the helper imports the
/// analysis proves pure are the common case there, and counting them makes
/// every call a write. The switch-label write scan keeps its own narrower
/// question — its fixtures pin pure member invocations as write-free — so
/// this wrapper belongs to the holder classification alone.
pub(in crate::embedded::walk) fn contains_mutation(expression: &Expression<'_>) -> bool {
    if crate::embedded::walk::variants::switch::labels::contains_write(expression) {
        return true;
    }
    #[derive(Default)]
    struct Calls {
        found: bool,
    }
    impl<'a> Visit<'a> for Calls {
        fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
            if matches!(
                unwrap_ts_wrappers(&call.callee),
                Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_)
            ) {
                self.found = true;
            }
            walk::walk_call_expression(self, call);
        }
    }
    let mut calls = Calls::default();
    calls.visit_expression(expression);
    calls.found
}
