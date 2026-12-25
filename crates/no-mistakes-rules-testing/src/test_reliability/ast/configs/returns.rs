use oxc_ast::ast::{Expression, FunctionBody, IfStatement, Statement, TryStatement};

/// One `return` of a callback.
pub(super) struct Returned<'ast> {
    pub(super) value: &'ast Expression<'ast>,
    /// The `if` conditions around it, and whether each one holds.
    pub(super) path: Vec<(&'ast Expression<'ast>, bool)>,
}

/// Every `return` value of one function body. Expressions are never entered, so
/// the returns of a nested function stay with it.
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
            Statement::ReturnStatement(statement) => self.returned(statement.argument.as_ref()),
            Statement::BlockStatement(block) => self.statements(&block.body),
            Statement::IfStatement(choice) => self.either(choice),
            Statement::TryStatement(attempt) => self.attempt(attempt),
            Statement::SwitchStatement(switch) => {
                for case in &switch.cases {
                    self.statements(&case.consequent);
                }
            }
            Statement::ForStatement(repeated) => self.statement(&repeated.body),
            Statement::ForInStatement(repeated) => self.statement(&repeated.body),
            Statement::ForOfStatement(repeated) => self.statement(&repeated.body),
            Statement::WhileStatement(repeated) => self.statement(&repeated.body),
            Statement::DoWhileStatement(repeated) => self.statement(&repeated.body),
            Statement::LabeledStatement(labeled) => self.statement(&labeled.body),
            _ => {}
        }
    }

    fn returned(&mut self, value: Option<&'ast Expression<'ast>>) {
        let path = self.path.clone();
        self.found
            .extend(value.map(|value| Returned { value, path }));
    }

    fn either(&mut self, choice: &'ast IfStatement<'ast>) {
        let branches = [
            (true, Some(&choice.consequent)),
            (false, choice.alternate.as_ref()),
        ];
        for (taken, branch) in branches {
            self.path.push((&choice.test, taken));
            if let Some(branch) = branch {
                self.statement(branch);
            }
            self.path.pop();
        }
    }

    /// A `return` in `finally` replaces the ones before it.
    fn attempt(&mut self, attempt: &'ast TryStatement<'ast>) {
        let before = self.found.len();
        self.statements(&attempt.block.body);
        if let Some(handler) = &attempt.handler {
            self.statements(&handler.body.body);
        }
        if let Some(last) = &attempt.finalizer {
            if last.body.iter().any(returns) {
                self.found.truncate(before);
            }
            self.statements(&last.body);
        }
    }
}

fn returns(statement: &Statement<'_>) -> bool {
    matches!(statement, Statement::ReturnStatement(_))
}
