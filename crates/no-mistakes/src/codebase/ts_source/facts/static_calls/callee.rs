//! What a callee expression can be.

use super::bindings::{member_expression, Bindings};
use super::origin::Origin;
use super::{Callee, CalleeCandidate};
use oxc_ast::ast::Expression;
use oxc_syntax::operator::AssignmentOperator;

pub(super) fn candidates<'a>(
    bindings: &mut Bindings<'_, 'a>,
    callee: &'a Expression<'a>,
) -> Vec<CalleeCandidate> {
    let mut found = Vec::new();
    add(bindings, callee, Reached::default(), &mut found);
    found
}

/// How the walk got to an expression.
#[derive(Clone, Copy, Default)]
struct Reached {
    /// It is only one of the things the callee may be.
    uncertain: bool,
    /// It is the function `.call`, `.apply` or `.bind` runs.
    indirect: bool,
}

impl Reached {
    fn maybe(self) -> Self {
        Self {
            uncertain: true,
            ..self
        }
    }

    fn candidate(self, callee: Callee) -> CalleeCandidate {
        CalleeCandidate {
            callee,
            certain: !self.uncertain,
            indirect: self.indirect,
        }
    }
}

fn add<'a>(
    bindings: &mut Bindings<'_, 'a>,
    expression: &'a Expression<'a>,
    reached: Reached,
    found: &mut Vec<CalleeCandidate>,
) {
    match expression.get_inner_expression() {
        Expression::Identifier(identifier) => {
            found.push(reached.candidate(Callee::Written(identifier.name.to_string())));
            let origin = bindings.identifier(identifier);
            imported(origin, reached, found);
        }
        // `(0, Setting)()`, as compilers write it.
        Expression::SequenceExpression(sequence) => {
            if let Some(last) = sequence.expressions.last() {
                add(bindings, last, reached, found);
            }
        }
        Expression::ConditionalExpression(conditional) => {
            add(bindings, &conditional.consequent, reached.maybe(), found);
            add(bindings, &conditional.alternate, reached.maybe(), found);
        }
        Expression::LogicalExpression(logical) => {
            add(bindings, &logical.left, reached.maybe(), found);
            add(bindings, &logical.right, reached.maybe(), found);
        }
        // `(cached = Setting)()` calls the right side.
        Expression::AssignmentExpression(assignment) => {
            let reached = if assignment.operator == AssignmentOperator::Assign {
                reached
            } else {
                reached.maybe()
            };
            add(bindings, &assignment.right, reached, found);
        }
        Expression::AwaitExpression(awaited) => {
            add(bindings, &awaited.argument, reached.maybe(), found);
        }
        other => {
            let origin = bindings.expression(other);
            imported(origin, reached, found);
            // A module may export these names, so the member above stays a
            // direct candidate beside the function it would run.
            if let Some(member) = member_expression(other) {
                let name = bindings.member_name(member);
                if matches!(name.as_deref(), Some("call" | "apply" | "bind")) {
                    let reached = Reached {
                        indirect: true,
                        ..reached
                    };
                    add(bindings, member.object(), reached, found);
                }
            }
        }
    }
}

fn imported(origin: Origin, reached: Reached, found: &mut Vec<CalleeCandidate>) {
    let mut push = |module, name, reached: Reached| {
        found.push(reached.candidate(Callee::Imported { module, name }));
    };
    match origin {
        Origin::Export(module, name) => push(module, Some(name), reached),
        // Calling a module object calls its default export, or whatever one
        // CommonJS assigned to `module.exports`.
        Origin::Module(module) => {
            push(module.clone(), Some("default".to_string()), reached);
            push(module, None, reached.maybe());
        }
        Origin::UnknownMember(module) => push(module, None, reached.maybe()),
        Origin::Either(origins) => {
            for origin in origins {
                imported(origin, reached.maybe(), found);
            }
        }
        Origin::Nested | Origin::Other => {}
    }
}
