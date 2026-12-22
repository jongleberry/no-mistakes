use super::transfers::transfers;
use crate::carriers::{Carriers, Carry};
use crate::ts::literals::unwrap_ast;
use oxc_ast::ast::{
    AssignmentExpression, CallExpression, Expression, ForStatementLeft, Statement,
    VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, UnaryOperator};

// What carries `seed` when `body` reaches the offset `until`.
pub(super) fn flow(body: &Statement<'_>, until: usize, seed: &str) -> Carriers {
    let mut flow = Flow {
        until,
        skip: None,
        sure: true,
        carriers: Carriers::new(seed),
    };
    flow.visit_statement(body);
    flow.carriers
}

// Whether `value`, read at `until`, holds what `seed` held because of a write
// after the retry loop at `retry`.
pub(super) fn holds(
    body: &Statement<'_>,
    retry: usize,
    until: usize,
    seed: &str,
    value: &Expression<'_>,
) -> bool {
    let mut flow = Flow {
        until,
        skip: Some(retry),
        sure: true,
        carriers: Carriers::new(seed),
    };
    flow.visit_statement(body);
    flow.value(value) != Carry::No
}

pub(super) struct Flow {
    until: usize,
    // The retry loop, whose writes do not count.
    skip: Option<usize>,
    sure: bool,
    pub(super) carriers: Carriers,
}

// Any read of a carrier, except as a count or a comparison.
struct Reads<'c>(&'c Carriers, bool);

impl<'a> Visit<'a> for Reads<'_> {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.1 |= self.0.of(&id.name) != Carry::No;
    }
    fn visit_expression(&mut self, expr: &Expression<'a>) {
        let count = match expr {
            Expression::StaticMemberExpression(m) => {
                matches!(m.property.name.as_str(), "length" | "size")
            }
            Expression::UnaryExpression(u) => u.operator == UnaryOperator::LogicalNot,
            Expression::BinaryExpression(b) => !matches!(b.operator, BinaryOperator::Addition),
            _ => false,
        };
        if !count {
            walk::walk_expression(self, expr);
        }
    }
}

impl Flow {
    pub(super) fn value(&self, expr: &Expression<'_>) -> Carry {
        let yes = |id: &str| self.carriers.of(id) == Carry::Yes;
        if transfers(expr, &yes) {
            return Carry::Yes;
        }
        let mut reads = Reads(&self.carriers, false);
        reads.visit_expression(expr);
        if reads.1 {
            Carry::Maybe
        } else {
            Carry::No
        }
    }

    pub(super) fn conditionally(&mut self, walk: impl FnOnce(&mut Self)) {
        let sure = std::mem::replace(&mut self.sure, false);
        walk(self);
        self.sure = sure;
    }

    fn bind(&mut self, left: &ForStatementLeft<'_>, value: Carry) {
        let ForStatementLeft::VariableDeclaration(v) = left else {
            return;
        };
        for id in v
            .declarations
            .iter()
            .flat_map(|d| d.id.get_binding_identifiers())
        {
            self.carriers.add(&id.name, value);
        }
    }
}

pub(super) fn root<'s>(expr: &'s Expression<'_>) -> Option<&'s str> {
    match unwrap_ast(expr) {
        Expression::Identifier(v) => Some(v.name.as_str()),
        Expression::StaticMemberExpression(m) => root(&m.object),
        Expression::ComputedMemberExpression(m) => root(&m.object),
        _ => None,
    }
}

impl<'a> Visit<'a> for Flow {
    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        let start = stmt.span().start as usize;
        let before = |skip| start == skip || stmt.span().end as usize <= skip;
        if start >= self.until || self.skip.is_some_and(before) {
            return;
        }
        match stmt {
            Statement::IfStatement(_)
            | Statement::ForStatement(_)
            | Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_)
            | Statement::SwitchStatement(_) => {
                self.conditionally(|flow| walk::walk_statement(flow, stmt));
            }
            Statement::ForOfStatement(f) => {
                let value = self.value(&f.right);
                self.bind(&f.left, value);
                self.conditionally(|flow| flow.visit_statement(&f.body));
            }
            Statement::ForInStatement(f) => {
                let value = self.value(&f.right);
                self.bind(&f.left, value);
                self.conditionally(|flow| flow.visit_statement(&f.body));
            }
            Statement::TryStatement(t) if (t.span.end as usize) < self.until => {
                self.conditionally(|flow| walk::walk_statement(flow, stmt));
            }
            _ => walk::walk_statement(self, stmt),
        }
    }

    // A callback or a declared function does not run here.
    fn visit_function(&mut self, _: &oxc_ast::ast::Function<'a>, _: oxc_syntax::scope::ScopeFlags) {
    }
    fn visit_arrow_function_expression(&mut self, _: &oxc_ast::ast::ArrowFunctionExpression<'a>) {}

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        if decl.span.end as usize > self.until {
            return;
        }
        for d in &decl.declarations {
            let value = d.init.as_ref().map_or(Carry::No, |e| self.value(e));
            for id in d.id.get_binding_identifiers() {
                let itself = d
                    .init
                    .as_ref()
                    .is_some_and(|e| super::helpers::mentions_id(e, &id.name));
                self.carriers.assign(&id.name, value, itself, self.sure);
            }
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_assignment_expression(&mut self, a: &AssignmentExpression<'a>) {
        if a.span.end as usize >= self.until {
            return;
        }
        let value = self.value(&a.right);
        match a.left.get_identifier_name() {
            Some(id) if a.operator == AssignmentOperator::Assign => {
                let itself = super::helpers::mentions_id(&a.right, id);
                self.carriers.assign(id, value, itself, self.sure);
            }
            Some(id) => self.carriers.add(id, value),
            None => {
                let target = a.left.as_member_expression().map(|m| m.object());
                if let Some(root) = target.and_then(root) {
                    self.carriers.add(root, value);
                }
            }
        }
        walk::walk_assignment_expression(self, a);
    }

    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        if (c.span.end as usize) < self.until {
            self.mutate(c);
        }
        walk::walk_call_expression(self, c);
    }
}
