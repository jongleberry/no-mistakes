//! The call-escape scan: what a callee may do to the objects it reaches.

use super::{unwrap_ts_wrappers, Assigned};
use oxc_ast::ast::Expression;

impl Assigned {
    /// Every local object an argument hands the callee: the root behind a
    /// member chain exactly as a bare argument, and every shared source an
    /// inline container stores — the object behind `{ options }` escapes
    /// through the call exactly as `options` itself does.
    fn argument_roots(expression: &Expression<'_>) -> Vec<String> {
        let mut roots = Vec::new();
        if let Some(root) = super::targets::write_root_name(expression) {
            roots.push(root);
        }
        super::shares::collect_shared(expression, &mut roots);
        roots.sort();
        roots.dedup();
        roots
    }

    /// A call may mutate the objects it reaches exactly as an explicit member
    /// write does: a method call on the object itself, and the objects passed
    /// into it. For a member callee like `Object.assign` no local proof either
    /// way exists, so the escape is unconditional. A bare callee the file
    /// itself declares is unproven exactly as far — its body may mutate what
    /// it receives and no sharing edge connects its parameter to the argument
    /// — so the escape records against the callee, resolved once every
    /// declaration is known; an undeclared callee is an import, the helpers
    /// the analysis proves pure, and stays out of it. A constructor is the
    /// same kind of unproven bare callee: its body may mutate what it is
    /// given exactly as a function's may.
    pub(super) fn note_call_escapes(
        &mut self,
        callee: &Expression<'_>,
        arguments: &[oxc_ast::ast::Argument<'_>],
    ) {
        let expressions: Vec<&Expression<'_>> =
            arguments.iter().filter_map(argument_expression).collect();
        self.note_escapes(callee, &expressions);
    }

    /// A tagged-template invocation is the same kind of call: the tag may
    /// mutate every interpolation exactly as a callee may mutate its
    /// arguments, and a bare tag the file declares is unproven as far.
    pub(super) fn note_tag_escapes(
        &mut self,
        tag: &Expression<'_>,
        expressions: &[&Expression<'_>],
    ) {
        self.note_escapes(tag, expressions);
    }

    fn note_escapes(&mut self, callee: &Expression<'_>, expressions: &[&Expression<'_>]) {
        let callee = unwrap_ts_wrappers(callee);
        if let Expression::Identifier(callee) = callee {
            for expression in expressions {
                for root in Self::argument_roots(expression) {
                    self.pending_escapes
                        .push((self.current, root, callee.name.to_string()));
                }
            }
            return;
        }
        // A function literal invoked in place is code the file itself
        // contains: its body may mutate what it receives exactly as a
        // declared callee's may, and no name resolution can connect its
        // parameters to the arguments, so the arguments escape unproven.
        if matches!(
            callee,
            Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_)
        ) {
            for expression in expressions {
                for root in Self::argument_roots(expression) {
                    self.pending_mutations.push((self.current, root));
                }
            }
            return;
        }
        let object = match callee {
            Expression::StaticMemberExpression(member) => Some(&member.object),
            Expression::ComputedMemberExpression(member) => Some(&member.object),
            _ => None,
        };
        let Some(object) = object else { return };
        self.note_member_write_root(object);
        for expression in expressions {
            for root in Self::argument_roots(expression) {
                self.pending_mutations.push((self.current, root));
            }
        }
    }
}

/// What an argument passes: itself, or what a spread spreads — the operand's
/// elements reach the callee exactly as direct arguments do.
fn argument_expression<'a>(argument: &'a oxc_ast::ast::Argument<'a>) -> Option<&'a Expression<'a>> {
    match argument {
        oxc_ast::ast::Argument::SpreadElement(spread) => Some(&spread.argument),
        other => other.as_expression(),
    }
}
