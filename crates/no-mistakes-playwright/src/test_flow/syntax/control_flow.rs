use super::Syntax;
use crate::test_flow::{containers, ContainerReferences, Statement as Event, TemplatePart, Trial};
use oxc_ast::ast::{ForStatementInit, Statement, TemplateLiteral};
use oxc_span::GetSpan;

impl Syntax<'_, '_> {
    pub(super) fn control_flow_statement(&self, statement: &Statement<'_>) -> Option<Event> {
        match statement {
            Statement::IfStatement(stmt) => Some(Event::If {
                line: self.line(stmt.span.start),
                condition: containers::collect(self, &stmt.test, Trial::Absent).references,
                consequent: self.single_statement(&stmt.consequent)?,
                alternate: match &stmt.alternate {
                    Some(alt) => Some(self.single_statement(alt)?),
                    None => None,
                },
            }),
            Statement::ForStatement(stmt) => Some(Event::Loop {
                line: self.line(stmt.span.start),
                header: self.for_header(
                    stmt.init.as_ref(),
                    stmt.test.as_ref(),
                    stmt.update.as_ref(),
                ),
                body: self.single_statement(&stmt.body)?,
            }),
            Statement::ForOfStatement(stmt) => Some(Event::Loop {
                line: self.line(stmt.span.start),
                header: containers::collect(self, &stmt.right, Trial::Absent).references,
                body: self.single_statement(&stmt.body)?,
            }),
            Statement::ForInStatement(stmt) => Some(Event::Loop {
                line: self.line(stmt.span.start),
                header: containers::collect(self, &stmt.right, Trial::Absent).references,
                body: self.single_statement(&stmt.body)?,
            }),
            Statement::WhileStatement(stmt) => Some(Event::Loop {
                line: self.line(stmt.span.start),
                header: containers::collect(self, &stmt.test, Trial::Absent).references,
                body: self.single_statement(&stmt.body)?,
            }),
            Statement::DoWhileStatement(stmt) => Some(Event::Loop {
                line: self.line(stmt.span.start),
                header: containers::collect(self, &stmt.test, Trial::Absent).references,
                body: self.single_statement(&stmt.body)?,
            }),
            _ => None,
        }
    }

    fn single_statement(&self, statement: &Statement<'_>) -> Option<Vec<Event>> {
        match statement {
            Statement::BlockStatement(block) => self.statements(&block.body),
            Statement::EmptyStatement(_) => Some(Vec::new()),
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
        if let Some(init) = init {
            match init {
                ForStatementInit::VariableDeclaration(decl) => {
                    for item in &decl.declarations {
                        if let Some(expr) = &item.init {
                            refs.extend(containers::collect(self, expr, Trial::Absent).references);
                        }
                    }
                }
                _ => {
                    if let Some(expr) = init.as_expression() {
                        refs.extend(containers::collect(self, expr, Trial::Absent).references);
                    }
                }
            }
        }
        if let Some(test) = test {
            refs.extend(containers::collect(self, test, Trial::Absent).references);
        }
        if let Some(update) = update {
            refs.extend(containers::collect(self, update, Trial::Absent).references);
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
                let span = expr.span();
                let raw = self
                    .source
                    .get(span.start as usize..span.end as usize)
                    .map(|slice| format!("${{{slice}}}"))
                    .unwrap_or_else(|| "${...}".into());
                let binding = match expr.get_inner_expression() {
                    oxc_ast::ast::Expression::Identifier(id) => self.symbol(id),
                    _ => None,
                };
                parts.push(TemplatePart::Substitution { binding, raw });
            }
        }
        parts
    }
}
