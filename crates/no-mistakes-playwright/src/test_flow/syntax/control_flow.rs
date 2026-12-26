use super::{record::is_plain_literal_array, Syntax};
use crate::test_flow::{containers, LowerError, Statement as Event, SwitchCase, Trial};
use oxc_ast::ast::{ArrayExpressionElement, Expression, Statement, SwitchStatement, TryStatement};

impl Syntax<'_, '_> {
    pub(super) fn control_flow_statement(
        &self,
        statement: &Statement<'_>,
    ) -> Result<Event, LowerError> {
        match statement {
            Statement::IfStatement(stmt) => self.if_statement(stmt),
            Statement::ForStatement(_)
            | Statement::ForOfStatement(_)
            | Statement::ForInStatement(_)
            | Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_) => self.loop_statement(statement),
            Statement::SwitchStatement(stmt) => self.switch_statement(stmt),
            Statement::TryStatement(stmt) => self.try_statement(stmt),
            Statement::ThrowStatement(stmt) => Ok(Event::Throw(
                self.line(stmt.span.start),
                self.value(&stmt.argument).unwrap_or_else(|_| {
                    // Throwing an opaque value still evaluates the whole expression.
                    crate::test_flow::Value::Container(Box::new(containers::collect(
                        self,
                        &stmt.argument,
                        Trial::Absent,
                    )))
                }),
            )),
            _ => Err(self.err(
                statement_span_start(statement),
                Self::unsupported_statement_reason(statement),
            )),
        }
    }

    fn if_statement(&self, stmt: &oxc_ast::ast::IfStatement<'_>) -> Result<Event, LowerError> {
        Ok(Event::If {
            line: self.line(stmt.span.start),
            condition: containers::collect(self, &stmt.test, Trial::Absent).references,
            consequent: self.single_statement(&stmt.consequent)?,
            alternate: match &stmt.alternate {
                Some(alt) => Some(self.single_statement(alt)?),
                None => None,
            },
        })
    }

    fn loop_statement(&self, statement: &Statement<'_>) -> Result<Event, LowerError> {
        let (span, header, source, binding, body, non_empty) = match statement {
            Statement::ForStatement(stmt) => (
                stmt.span.start,
                self.for_header(stmt.init.as_ref(), stmt.test.as_ref(), stmt.update.as_ref()),
                self.for_header(stmt.init.as_ref(), None, None),
                None,
                &stmt.body,
                false,
            ),
            Statement::ForOfStatement(stmt) => {
                let non_empty = !stmt.r#await
                    && matches!(
                        stmt.right.get_inner_expression(),
                        Expression::ArrayExpression(array)
                            if !array.elements.is_empty()
                                && !array
                                    .elements
                                    .iter()
                                    .any(|el| matches!(el, ArrayExpressionElement::SpreadElement(_)))
                    );
                let binding = if !stmt.r#await && is_plain_literal_array(&stmt.right) {
                    None
                } else {
                    super::patterns::collect_for_of_symbols(&stmt.left, self.semantic)
                };
                let mut header = containers::collect(self, &stmt.right, Trial::Absent).references;
                super::patterns::collect_for_of_defaults(self, &stmt.left, &mut header);
                (
                    stmt.span.start,
                    header,
                    containers::collect(self, &stmt.right, Trial::Absent).references,
                    binding,
                    &stmt.body,
                    non_empty,
                )
            }
            Statement::ForInStatement(stmt) => (
                stmt.span.start,
                containers::collect(self, &stmt.right, Trial::Absent).references,
                containers::collect(self, &stmt.right, Trial::Absent).references,
                None,
                &stmt.body,
                false,
            ),
            Statement::WhileStatement(stmt) => (
                stmt.span.start,
                containers::collect(self, &stmt.test, Trial::Absent).references,
                crate::test_flow::ContainerReferences::default(),
                None,
                &stmt.body,
                false,
            ),
            Statement::DoWhileStatement(stmt) => (
                stmt.span.start,
                containers::collect(self, &stmt.test, Trial::Absent).references,
                crate::test_flow::ContainerReferences::default(),
                None,
                &stmt.body,
                true,
            ),
            _ => unreachable!("loop_statement only matches loop statements"),
        };
        Ok(Event::Loop {
            line: self.line(span),
            header,
            source,
            binding,
            body: self.single_statement(body)?,
            non_empty,
        })
    }

    fn switch_statement(&self, stmt: &SwitchStatement<'_>) -> Result<Event, LowerError> {
        let mut cases = Vec::with_capacity(stmt.cases.len());
        let mut has_default = false;
        for case in &stmt.cases {
            let test = match &case.test {
                Some(expr) => containers::collect(self, expr, Trial::Absent).references,
                None => {
                    has_default = true;
                    crate::test_flow::ContainerReferences::default()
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
        Ok(Event::Switch {
            line: self.line(stmt.span.start),
            discriminant: containers::collect(self, &stmt.discriminant, Trial::Absent).references,
            cases,
            has_default,
        })
    }

    fn try_statement(&self, stmt: &TryStatement<'_>) -> Result<Event, LowerError> {
        Ok(Event::Try {
            line: self.line(stmt.span.start),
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

    fn single_statement(&self, statement: &Statement<'_>) -> Result<Vec<Event>, LowerError> {
        match statement {
            Statement::BlockStatement(block) => self.statements(&block.body),
            _ => self.statements(std::slice::from_ref(statement)),
        }
    }
}

fn statement_span_start(statement: &Statement<'_>) -> u32 {
    use oxc_span::GetSpan;
    statement.span().start
}
