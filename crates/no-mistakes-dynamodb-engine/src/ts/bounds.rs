use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, BinaryOperator, Expression, SimpleAssignmentTarget,
    Statement, UpdateOperator,
};

// A nested loop's break cannot stop this paginator.
pub(super) fn has_counter_break(body: &Statement<'_>) -> bool {
    let Statement::BlockStatement(block) = body else {
        return false;
    };
    let mut counters = rustc_hash::FxHashSet::default();
    for stmt in &block.body {
        if let Statement::ExpressionStatement(s) = stmt {
            match &s.expression {
                Expression::AssignmentExpression(a)
                    if a.operator == AssignmentOperator::Addition
                        && matches!(&a.right,Expression::NumericLiteral(n) if n.value>0.0) =>
                {
                    if let AssignmentTarget::AssignmentTargetIdentifier(id) = &a.left {
                        counters.insert(id.name.as_str());
                    }
                }
                Expression::UpdateExpression(u) if u.operator == UpdateOperator::Increment => {
                    if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &u.argument {
                        counters.insert(id.name.as_str());
                    }
                }
                _ => {}
            }
        }
        let Statement::IfStatement(test) = stmt else {
            continue;
        };
        let Expression::BinaryExpression(b) = &test.test else {
            continue;
        };
        let Expression::Identifier(id) = &b.left else {
            continue;
        };
        if counters.contains(id.name.as_str())
            && matches!(
                b.operator,
                BinaryOperator::GreaterThan | BinaryOperator::GreaterEqualThan
            )
            && matches!(
                b.right,
                Expression::NumericLiteral(_) | Expression::Identifier(_)
            )
            && matches!(&test.consequent,Statement::BreakStatement(br) if br.label.is_none())
        {
            return true;
        }
    }
    false
}
