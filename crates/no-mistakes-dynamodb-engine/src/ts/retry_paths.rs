use super::literals::unwrap_ast;
use oxc_ast::ast::{BindingPattern, Expression, Statement};
use oxc_span::GetSpan;

fn statements<'a>(body: &'a Statement<'a>) -> &'a [Statement<'a>] {
    match body {
        Statement::BlockStatement(block) => &block.body,
        stmt => std::slice::from_ref(stmt),
    }
}

// The flow index checks the assigned value and declaration identity separately.
// Stop at anything that can branch or replace a local before the assignment.
pub(super) fn direct_target<'a>(body: &'a Statement<'a>) -> Option<&'a str> {
    for statement in statements(body) {
        match statement {
            Statement::VariableDeclaration(decl)
                if decl.declarations.iter().all(|d| {
                    matches!(d.id, BindingPattern::BindingIdentifier(_))
                        && d.init.as_ref().is_some_and(|e| {
                            matches!(
                                unwrap_ast(e),
                                Expression::Identifier(_)
                                    | Expression::NumericLiteral(_)
                                    | Expression::BooleanLiteral(_)
                                    | Expression::StringLiteral(_)
                                    | Expression::StaticMemberExpression(_)
                            )
                        })
                }) => {}
            Statement::ExpressionStatement(e) => {
                let Expression::AssignmentExpression(a) = unwrap_ast(&e.expression) else {
                    return None;
                };
                return a
                    .operator
                    .is_assign()
                    .then(|| a.left.get_identifier_name())
                    .flatten();
            }
            _ => return None,
        }
    }
    None
}

// A delay before a branch covers both arms. Inside an arm it only covers
// continues reached through that arm, never the loop's ordinary fallthrough.
pub(super) fn delayed(
    body: &Statement<'_>,
    edge: usize,
    timer: &impl Fn(&Expression<'_>) -> bool,
) -> bool {
    for stmt in statements(body) {
        // A protected continue runs finally before leaving. A continue
        // inside cleanup itself may bypass the timer.
        if let Statement::TryStatement(t) = stmt {
            if t.span.start as usize <= edge && t.finalizer.as_ref().is_some_and(|block| {
                (edge < block.span.start as usize || edge >= block.span.end as usize)
                    && matches!(block.body.first(), Some(Statement::ExpressionStatement(e)) if timer(&e.expression))
            }) {
                return true;
            }
        }
        if stmt.span().end as usize <= edge {
            if matches!(stmt, Statement::ExpressionStatement(e) if timer(&e.expression)) {
                return true;
            }
            continue;
        }
        return match stmt {
            Statement::IfStatement(branch) => std::iter::once(&branch.consequent)
                .chain(branch.alternate.iter())
                .any(|arm| {
                    arm.span().start as usize <= edge
                        && edge < arm.span().end as usize
                        && delayed(arm, edge, timer)
                }),
            Statement::BlockStatement(_) => delayed(stmt, edge, timer),
            _ => false,
        };
    }
    false
}

impl crate::flow_index::FlowIndex {
    pub(super) fn terminal(&self, stmt: &Statement<'_>) -> bool {
        match stmt {
            Statement::IfStatement(i) => {
                self.terminal(&i.consequent)
                    && i.alternate.as_ref().is_some_and(|stmt| self.terminal(stmt))
            }
            Statement::BlockStatement(b) => b.body.last().is_some_and(|stmt| self.terminal(stmt)),
            Statement::ContinueStatement(_) | Statement::ThrowStatement(_) => true,
            _ => self.exits(stmt, true),
        }
    }
}
