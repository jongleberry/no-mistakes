use oxc_ast::ast::{Expression, FunctionBody, Statement};

/// One `return` of a callback.
pub(super) struct Returned<'ast> {
    pub(super) value: &'ast Expression<'ast>,
    /// The `if` conditions around it, and whether each one holds.
    pub(super) path: Vec<(&'ast Expression<'ast>, bool)>,
}

/// Every `return` value of one callback body, through the control flow an
/// ordinary config uses. Expressions are never entered, so the returns of a
/// nested function stay with it.
pub(super) fn collect_returns<'ast>(body: &'ast FunctionBody<'ast>) -> Vec<Returned<'ast>> {
    let mut returns = Returns::default();
    returns.statements(&body.statements);
    returns.found
}

#[derive(Default)]
struct Returns<'ast> {
    path: Vec<(&'ast Expression<'ast>, bool)>,
    found: Vec<Returned<'ast>>,
}

impl<'ast> Returns<'ast> {
    fn statements(&mut self, statements: &'ast [Statement<'ast>]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &'ast Statement<'ast>) {
        match statement {
            Statement::ReturnStatement(statement) => {
                if let Some(value) = &statement.argument {
                    let path = self.path.clone();
                    self.found.push(Returned { value, path });
                }
            }
            Statement::BlockStatement(block) => self.statements(&block.body),
            Statement::IfStatement(branch) => {
                self.branch(&branch.test, true, &branch.consequent);
                if let Some(alternate) = &branch.alternate {
                    self.branch(&branch.test, false, alternate);
                }
            }
            Statement::DoWhileStatement(body) => self.statement(&body.body),
            Statement::WhileStatement(body) => self.statement(&body.body),
            Statement::ForStatement(body) => self.statement(&body.body),
            Statement::ForInStatement(body) => self.statement(&body.body),
            Statement::ForOfStatement(body) => self.statement(&body.body),
            Statement::LabeledStatement(labeled) => self.statement(&labeled.body),
            Statement::TryStatement(attempt) => {
                let last = attempt.finalizer.as_ref().map(|block| &block.body);
                // A `return` in `finally` replaces the ones before it.
                if !last.is_some_and(|last| last.iter().any(returns)) {
                    self.statements(&attempt.block.body);
                    if let Some(handler) = &attempt.handler {
                        self.statements(&handler.body.body);
                    }
                }
                if let Some(last) = last {
                    self.statements(last);
                }
            }
            Statement::SwitchStatement(switch) => {
                for case in &switch.cases {
                    self.statements(&case.consequent);
                }
            }
            _ => {}
        }
    }

    fn branch(&mut self, test: &'ast Expression<'ast>, taken: bool, body: &'ast Statement<'ast>) {
        self.path.push((test, taken));
        self.statement(body);
        self.path.pop();
    }
}

fn returns(statement: &Statement<'_>) -> bool {
    matches!(statement, Statement::ReturnStatement(_))
}
