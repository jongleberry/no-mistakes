use super::Syntax;
use crate::test_flow::{
    containers, ContainerReferences, Statement as Event, SwitchCase, TemplatePart, Trial,
};
use oxc_ast::ast::{ForStatementInit, Statement, SwitchStatement, TemplateLiteral, TryStatement};

impl Syntax<'_, '_> {
    pub(super) fn control_flow_statement(&self, statement: &Statement<'_>) -> Option<Event> {
        match statement {
            Statement::IfStatement(stmt) => self.if_statement(stmt),
            Statement::ForStatement(_)
            | Statement::ForOfStatement(_)
            | Statement::ForInStatement(_)
            | Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_) => self.loop_statement(statement),
            Statement::SwitchStatement(stmt) => self.switch_statement(stmt),
            Statement::TryStatement(stmt) => self.try_statement(stmt),
            Statement::ThrowStatement(stmt) => Some(Event::Throw(
                self.line(stmt.span.start),
                self.value(&stmt.argument)
                    .unwrap_or(crate::test_flow::Value::Other),
            )),
            _ => None,
        }
    }

    fn if_statement(&self, stmt: &oxc_ast::ast::IfStatement<'_>) -> Option<Event> {
        Some(Event::If {
            line: self.line(stmt.span.start),
            condition: containers::collect(self, &stmt.test, Trial::Absent).references,
            consequent: self.single_statement(&stmt.consequent)?,
            alternate: match &stmt.alternate {
                Some(alt) => Some(self.single_statement(alt)?),
                None => None,
            },
        })
    }

    fn loop_statement(&self, statement: &Statement<'_>) -> Option<Event> {
        let (span, header, source, body) = match statement {
            Statement::ForStatement(stmt) => (
                stmt.span.start,
                self.for_header(stmt.init.as_ref(), stmt.test.as_ref(), stmt.update.as_ref()),
                self.for_header(stmt.init.as_ref(), None, None),
                &stmt.body,
            ),
            Statement::ForOfStatement(stmt) => (
                stmt.span.start,
                containers::collect(self, &stmt.right, Trial::Absent).references,
                containers::collect(self, &stmt.right, Trial::Absent).references,
                &stmt.body,
            ),
            Statement::ForInStatement(stmt) => (
                stmt.span.start,
                containers::collect(self, &stmt.right, Trial::Absent).references,
                containers::collect(self, &stmt.right, Trial::Absent).references,
                &stmt.body,
            ),
            Statement::WhileStatement(stmt) => (
                stmt.span.start,
                containers::collect(self, &stmt.test, Trial::Absent).references,
                ContainerReferences::default(),
                &stmt.body,
            ),
            Statement::DoWhileStatement(stmt) => (
                stmt.span.start,
                containers::collect(self, &stmt.test, Trial::Absent).references,
                ContainerReferences::default(),
                &stmt.body,
            ),
            _ => return None,
        };
        Some(Event::Loop {
            line: self.line(span),
            header,
            source,
            body: self.single_statement(body)?,
        })
    }

    fn switch_statement(&self, stmt: &SwitchStatement<'_>) -> Option<Event> {
        let mut cases = Vec::with_capacity(stmt.cases.len());
        let mut has_default = false;
        for case in &stmt.cases {
            let test = match &case.test {
                Some(expr) => containers::collect(self, expr, Trial::Absent).references,
                None => {
                    has_default = true;
                    ContainerReferences::default()
                }
            };
            let ends_with_break =
                matches!(case.consequent.last(), Some(Statement::BreakStatement(_)));
            let slice = if ends_with_break {
                &case.consequent[..case.consequent.len() - 1]
            } else {
                &case.consequent[..]
            };
            let body = self.statements(slice)?;
            let ends_with_return = matches!(
                body.last(),
                Some(Event::Return(..) | Event::ReturnVoid | Event::Throw(..))
            );
            cases.push(SwitchCase {
                test,
                body,
                falls_through: !ends_with_break && !ends_with_return,
            });
        }
        Some(Event::Switch {
            line: self.line(stmt.span.start),
            discriminant: containers::collect(self, &stmt.discriminant, Trial::Absent).references,
            cases,
            has_default,
        })
    }

    fn try_statement(&self, stmt: &TryStatement<'_>) -> Option<Event> {
        Some(Event::Try {
            block: self.statements(&stmt.block.body)?,
            handler: match &stmt.handler {
                Some(handler) => Some(self.statements(&handler.body.body)?),
                None => None,
            },
            finalizer: match &stmt.finalizer {
                Some(finalizer) => Some(self.statements(&finalizer.body)?),
                None => None,
            },
        })
    }

    fn single_statement(&self, statement: &Statement<'_>) -> Option<Vec<Event>> {
        match statement {
            Statement::BlockStatement(block) => self.statements(&block.body),
            _ => self.statements(std::slice::from_ref(statement)),
        }
    }

    fn for_header(
        &self,
        init: Option<&ForStatementInit<'_>>,
        test: Option<&oxc_ast::ast::Expression<'_>>,
        update: Option<&oxc_ast::ast::Expression<'_>>,
    ) -> ContainerReferences {
        let mut refs = ContainerReferences::default();
        if let Some(ForStatementInit::VariableDeclaration(decl)) = init {
            for expr in decl
                .declarations
                .iter()
                .filter_map(|item| item.init.as_ref())
            {
                refs.extend(containers::collect(self, expr, Trial::Absent).references);
            }
        } else if let Some(expr) = init.and_then(ForStatementInit::as_expression) {
            refs.extend(containers::collect(self, expr, Trial::Absent).references);
        }
        for expr in [test, update].into_iter().flatten() {
            refs.extend(containers::collect(self, expr, Trial::Absent).references);
        }
        refs
    }

    pub(super) fn template_parts(&self, template: &TemplateLiteral<'_>) -> Vec<TemplatePart> {
        let mut parts = Vec::with_capacity(template.quasis.len() + template.expressions.len());
        for (index, quasi) in template.quasis.iter().enumerate() {
            let text = quasi
                .value
                .cooked
                .and_then(|s| s.as_str())
                .unwrap_or(quasi.value.raw.as_str());
            if !text.is_empty() {
                parts.push(TemplatePart::Text(text.into()));
            }
            if let Some(expr) = template.expressions.get(index) {
                let binding = match expr.get_inner_expression() {
                    oxc_ast::ast::Expression::Identifier(id) => self.symbol(id),
                    _ => None,
                };
                parts.push(TemplatePart::Substitution(binding));
            }
        }
        parts
    }
}
