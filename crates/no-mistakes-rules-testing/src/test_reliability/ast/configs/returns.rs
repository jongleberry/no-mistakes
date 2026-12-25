use oxc_ast::ast::{Expression, FunctionBody, IfStatement, Statement, TryStatement};
use oxc_ast::AstKind;
use oxc_semantic::AstNodes;
use oxc_span::{GetSpan, Span};

/// One `return` of a callback.
pub(super) struct Returned<'ast> {
    pub(super) value: &'ast Expression<'ast>,
    /// The `if` conditions around it, and whether each one holds.
    pub(super) path: Vec<(&'ast Expression<'ast>, bool)>,
}

/// Every `return` value of one function body. The returns of a nested function
/// stay with it.
pub(super) fn collect_returns<'ast>(
    body: &'ast FunctionBody<'ast>,
    nodes: &AstNodes<'ast>,
) -> Vec<Returned<'ast>> {
    let mut returns = Returns {
        nodes,
        body: body.span,
        path: Vec::new(),
        found: Vec::new(),
    };
    returns.statements(&body.statements);
    returns.found
}

struct Returns<'nodes, 'ast> {
    nodes: &'nodes AstNodes<'ast>,
    body: Span,
    path: Vec<(&'ast Expression<'ast>, bool)>,
    found: Vec<Returned<'ast>>,
}

impl<'ast> Returns<'_, 'ast> {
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
            Statement::ForStatement(_)
            | Statement::ForInStatement(_)
            | Statement::ForOfStatement(_)
            | Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_)
            | Statement::LabeledStatement(_) => self.inside(statement.span()),
            _ => {}
        }
    }

    /// Every `return` of this body in a loop, whatever leads to it.
    fn inside(&mut self, statement: Span) {
        for node in self.nodes.iter() {
            if let AstKind::ReturnStatement(returned) = node.kind() {
                let mut around = self.nodes.ancestor_kinds(node.id());
                let owner = around.find_map(|kind| match kind {
                    AstKind::FunctionBody(body) => Some(body.span),
                    _ => None,
                });
                if statement.contains_inclusive(returned.span) && owner == Some(self.body) {
                    self.returned(returned.argument.as_ref());
                }
            }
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
