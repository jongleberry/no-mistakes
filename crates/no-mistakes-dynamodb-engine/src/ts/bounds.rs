use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, BinaryOperator, Expression, SimpleAssignmentTarget,
    Statement, UpdateOperator,
};

// A nested loop's break cannot stop this paginator.
pub(super) fn has_counter_break(body: &Statement<'_>, labels: Vec<String>) -> bool {
    let Statement::BlockStatement(block) = body else {
        return false;
    };
    let mut counters = rustc_hash::FxHashSet::default();
    for (index, stmt) in block.body.iter().enumerate() {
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
            return !can_skip_cap(&block.body[..index], labels);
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
        fn visit_statement(&mut self, stmt: &Statement<'a>) {
            use oxc_ast::ast::{ForStatementInit, ForStatementLeft};
            let shadow = match stmt {
                Statement::ForStatement(s) => match &s.init {
                    Some(ForStatementInit::VariableDeclaration(d)) => shadows(d, self.name),
                    _ => false,
                },
                Statement::ForInStatement(s) => matches!(&s.left, ForStatementLeft::VariableDeclaration(d) if shadows(d,self.name)),
                Statement::ForOfStatement(s) => matches!(&s.left, ForStatementLeft::VariableDeclaration(d) if shadows(d,self.name)),
                Statement::BlockStatement(s) => s.body.iter().any(|child| matches!(child,Statement::VariableDeclaration(d) if shadows(d,self.name))),
                _ => false,
            };
            if !shadow {
                walk::walk_statement(self, stmt);
            }
        }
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
    // Visit the body itself even if it declares the counter. Only nested
    // lexical scopes may shadow it without resetting it on every iteration.
    walk::walk_statement(&mut writes, body);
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

fn shadows(decl: &oxc_ast::ast::VariableDeclaration<'_>, name: &str) -> bool {
    decl.kind.is_lexical()
        && decl.declarations.iter().any(|d| {
            d.id.get_binding_identifier()
                .is_some_and(|id| id.name == name)
        })
}

// Only labels attached directly to this loop can target it. A jump to
// an enclosing loop exits the paginator rather than requesting another page.
pub(super) fn record_label(
    labels: &mut rustc_hash::FxHashMap<u32, Vec<String>>,
    label: &oxc_ast::ast::LabeledStatement<'_>,
) {
    use oxc_span::GetSpan;
    let mut target = &label.body;
    while let Statement::LabeledStatement(inner) = target {
        target = &inner.body;
    }
    if target.is_iteration_statement() {
        labels
            .entry(target.span().start)
            .or_default()
            .push(label.label.name.to_string());
    }
}
fn can_skip_cap(prefix: &[Statement<'_>], labels: Vec<String>) -> bool {
    use oxc_ast::ast::ContinueStatement;
    use oxc_ast_visit::{walk, Visit};
    #[derive(Default)]
    struct Jumps {
        nested: usize,
        labels: Vec<String>,
        escapes: bool,
    }
    impl<'a> Visit<'a> for Jumps {
        fn visit_statement(&mut self, stmt: &Statement<'a>) {
            let nested = usize::from(stmt.is_iteration_statement());
            self.nested += nested;
            walk::walk_statement(self, stmt);
            self.nested -= nested;
        }
        fn visit_continue_statement(&mut self, stmt: &ContinueStatement<'a>) {
            self.escapes |= match &stmt.label {
                Some(label) => self.labels.iter().any(|name| name == label.name.as_str()),
                None => self.nested == 0,
            };
        }
    }
    let mut jumps = Jumps {
        labels,
        ..Default::default()
    };
    for stmt in prefix {
        jumps.visit_statement(stmt);
    }
    jumps.escapes
}
