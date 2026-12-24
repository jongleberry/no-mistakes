use oxc_ast::ast::{Expression, FunctionBody, Statement};

/// Every `return` value of one callback body, through the control flow an
/// ordinary config uses. Expressions are never entered, so the returns of a
/// nested function stay with it.
pub(super) fn collect_returns<'ast>(
    body: &'ast FunctionBody<'ast>,
    returned: &mut Vec<&'ast Expression<'ast>>,
) {
    collect_statements(&body.statements, returned);
}

fn collect_statements<'ast>(
    statements: &'ast [Statement<'ast>],
    returned: &mut Vec<&'ast Expression<'ast>>,
) {
    for statement in statements {
        match statement {
            Statement::ReturnStatement(statement) => {
                if let Some(argument) = &statement.argument {
                    returned.push(argument);
                }
            }
            Statement::BlockStatement(block) => collect_statements(&block.body, returned),
            Statement::IfStatement(branch) => {
                collect_statements(std::slice::from_ref(&branch.consequent), returned);
                if let Some(alternate) = &branch.alternate {
                    collect_statements(std::slice::from_ref(alternate), returned);
                }
            }
            Statement::DoWhileStatement(body) => {
                collect_statements(std::slice::from_ref(&body.body), returned);
            }
            Statement::WhileStatement(body) => {
                collect_statements(std::slice::from_ref(&body.body), returned);
            }
            Statement::ForStatement(body) => {
                collect_statements(std::slice::from_ref(&body.body), returned);
            }
            Statement::ForInStatement(body) => {
                collect_statements(std::slice::from_ref(&body.body), returned);
            }
            Statement::ForOfStatement(body) => {
                collect_statements(std::slice::from_ref(&body.body), returned);
            }
            Statement::LabeledStatement(labeled) => {
                collect_statements(std::slice::from_ref(&labeled.body), returned);
            }
            Statement::TryStatement(attempt) => {
                collect_statements(&attempt.block.body, returned);
                if let Some(handler) = &attempt.handler {
                    collect_statements(&handler.body.body, returned);
                }
                if let Some(finalizer) = &attempt.finalizer {
                    collect_statements(&finalizer.body, returned);
                }
            }
            Statement::SwitchStatement(switch) => {
                for case in &switch.cases {
                    collect_statements(&case.consequent, returned);
                }
            }
            _ => {}
        }
    }
}
