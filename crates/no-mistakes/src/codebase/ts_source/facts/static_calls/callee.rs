//! What a callee expression can be.

use super::bindings::Bindings;
use super::origin::Origin;
use super::{Callee, CalleeCandidate};
use oxc_ast::ast::Expression;
use oxc_syntax::operator::AssignmentOperator;

/// The candidates, and whether the call goes through `.call`, `.apply` or `.bind`.
pub(super) fn candidates<'a>(
    bindings: &mut Bindings<'_, 'a>,
    callee: &'a Expression<'a>,
) -> (Vec<CalleeCandidate>, bool) {
    let mut found = Vec::new();
    add(bindings, callee, true, &mut found);
    if !found.is_empty() {
        return (found, false);
    }
    if let Expression::StaticMemberExpression(member) = callee.get_inner_expression() {
        if matches!(member.property.name.as_str(), "call" | "apply" | "bind") {
            add(bindings, &member.object, true, &mut found);
            return (found, true);
        }
    }
    (found, false)
}

fn add<'a>(
    bindings: &mut Bindings<'_, 'a>,
    expression: &'a Expression<'a>,
    certain: bool,
    found: &mut Vec<CalleeCandidate>,
) {
    match expression.get_inner_expression() {
        Expression::Identifier(identifier) => {
            found.push(CalleeCandidate {
                callee: Callee::Written(identifier.name.to_string()),
                certain,
            });
            let origin = bindings.identifier(identifier);
            imported(origin, certain, found);
        }
        // `(0, Setting)()`, as compilers write it.
        Expression::SequenceExpression(sequence) => {
            if let Some(last) = sequence.expressions.last() {
                add(bindings, last, certain, found);
            }
        }
        Expression::ConditionalExpression(conditional) => {
            add(bindings, &conditional.consequent, false, found);
            add(bindings, &conditional.alternate, false, found);
        }
        Expression::LogicalExpression(logical) => {
            add(bindings, &logical.left, false, found);
            add(bindings, &logical.right, false, found);
        }
        // `(cached = Setting)()` calls the right side.
        Expression::AssignmentExpression(assignment) => {
            let certain = certain && assignment.operator == AssignmentOperator::Assign;
            add(bindings, &assignment.right, certain, found);
        }
        Expression::AwaitExpression(awaited) => {
            add(bindings, &awaited.argument, false, found);
        }
        // `(namespace?.Name)()`
        Expression::ChainExpression(chain) => {
            if let Some(member) = chain.expression.as_member_expression() {
                let name = member
                    .static_property_name()
                    .map(|name| name.display().to_string());
                let origin = bindings.expression(member.object());
                imported(origin.member(name.as_deref()), certain, found);
            }
        }
        member if member.is_member_expression() => {
            let origin = bindings.expression(member);
            imported(origin, certain, found);
        }
        _ => {}
    }
}

fn imported(origin: Origin, certain: bool, found: &mut Vec<CalleeCandidate>) {
    let mut push = |module, name, certain| {
        found.push(CalleeCandidate {
            callee: Callee::Imported { module, name },
            certain,
        });
    };
    match origin {
        Origin::Export(module, name) => push(module, Some(name), certain),
        // Calling a module object calls its default export, or whatever one
        // CommonJS assigned to `module.exports`.
        Origin::Module(module) => {
            push(module.clone(), Some("default".to_string()), certain);
            push(module, None, false);
        }
        Origin::UnknownMember(module) => push(module, None, false),
        Origin::Either(origins) => {
            for origin in origins {
                imported(origin, false, found);
            }
        }
        Origin::Nested | Origin::Other => {}
    }
}
