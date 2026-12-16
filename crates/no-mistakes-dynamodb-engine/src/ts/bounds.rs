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
            && writes(body, id.name.as_str()) == 1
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

// The increment must be the only write. A local declaration also resets
// the counter each time execution enters the body.
fn writes(body: &Statement<'_>, name: &str) -> usize {
    use oxc_ast_visit::{walk, Visit};
    struct Writes<'n> {
        name: &'n str,
        count: usize,
    }
    impl<'a> Visit<'a> for Writes<'_> {
        fn visit_binding_identifier(&mut self, id: &oxc_ast::ast::BindingIdentifier<'a>) {
            self.count += usize::from(id.name == self.name);
        }
        fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
            if matches!(target,SimpleAssignmentTarget::AssignmentTargetIdentifier(id) if id.name == self.name)
            {
                self.count += 1;
            }
            walk::walk_simple_assignment_target(self, target);
        }
    }
    let mut writes = Writes { name, count: 0 };
    writes.visit_statement(body);
    writes.count
}

pub(super) fn counted_for(s: &oxc_ast::ast::ForStatement<'_>) -> bool {
    let (Some(Expression::BinaryExpression(test)), Some(Expression::UpdateExpression(update))) =
        (&s.test, &s.update)
    else {
        return false;
    };
    let (Expression::Identifier(counter), SimpleAssignmentTarget::AssignmentTargetIdentifier(id)) =
        (&test.left, &update.argument)
    else {
        return false;
    };
    counter.name == id.name
        && matches!(
            test.operator,
            BinaryOperator::LessThan | BinaryOperator::LessEqualThan
        )
        && update.operator == UpdateOperator::Increment
        && matches!(
            test.right,
            Expression::NumericLiteral(_) | Expression::Identifier(_)
        )
        && writes(&s.body, id.name.as_str()) == 0
}
