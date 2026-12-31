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
    impl Calls<'_> {
        // A callee nothing local proves pure may mutate what it receives: a
        // bare one the file itself declares exactly as the escape scan
        // answers, a member one exactly as a member-callee call — no local
        // proof either way exists for it. An undeclared bare callee is an
        // import or a global — the analyzable helpers — and stays out.
        fn note_callee(&mut self, callee: &Expression<'_>, position: u32) {
            match unwrap_ts_wrappers(callee) {
                Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) => {
                    self.found = true;
                }
                Expression::Identifier(callee)
                    if self
                        .visitor
                        .declares_locally(callee.name.as_str(), position) =>
                {
                    self.found = true;
                }
                // An undeclared bare callee alone stays out: it is the
                // imports and globals the analysis answers. Every other
                // callee form — a function literal invoked in place, a
                // conditional selection, a call result — is code no
                // resolution can prove pure exactly as a declared callee
                // is, and nothing connects what it is to what it may
                // mutate.
                Expression::Identifier(_) => {}
                _ => self.found = true,
            }
        }
    }
    impl<'a> Visit<'a> for Calls<'_> {
        // Creating a function runs nothing inside it: a call in its body is
        // an effect of invoking it, never of writing the object that holds
        // it, exactly as the write scan above already answers. An invocation
        // in place still counts — the call itself is what the callee scan
        // reads, before the body would matter.
        fn visit_function(
            &mut self,
            _: &oxc_ast::ast::Function<'a>,
            _: oxc_syntax::scope::ScopeFlags,
        ) {
        }

        fn visit_arrow_function_expression(
            &mut self,
            _: &oxc_ast::ast::ArrowFunctionExpression<'a>,
        ) {
        }

        fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
            if super::call_result::membership(self.visitor, call) {
                return;
            }
            // A namespace export invoked without arguments has no local
            // receiver or input to mutate. Its return still needs settlement.
            if call.arguments.is_empty() {
                if let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee)
                {
                    if matches!(unwrap_ts_wrappers(&member.object), Expression::Identifier(id)
                        if self.visitor.constant_namespaces.contains(id.name.as_str())
                            && !self.visitor.shadowed_locally(id.name.as_str()))
                    {
                        return;
                    }
                }
            }
            self.note_callee(&call.callee, call.span.start);
            walk::walk_call_expression(self, call);
        }

        fn visit_new_expression(&mut self, expression: &oxc_ast::ast::NewExpression<'a>) {
            self.note_callee(&expression.callee, expression.span.start);
            walk::walk_new_expression(self, expression);
        }

        // A tagged-template invocation is the same kind of call: the tag may
        // mutate every interpolation exactly as a callee may mutate its
        // arguments, and a bare tag the file declares is unproven as far.
        fn visit_tagged_template_expression(
            &mut self,
            template: &oxc_ast::ast::TaggedTemplateExpression<'a>,
        ) {
            self.note_callee(&template.tag, template.span.start);
            walk::walk_tagged_template_expression(self, template);
        }
    }
    let mut calls = Calls {
        found: false,
        visitor,
    };
    calls.visit_expression(expression);
    calls.found
}
