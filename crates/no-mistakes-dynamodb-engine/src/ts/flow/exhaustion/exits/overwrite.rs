//! A plain `=` that leaves only the latest chunk's leftovers in a variable.
//! Anything that might keep or surface the earlier ones counts as saving them.
use super::super::Tail;
use super::helpers::mentions_id;
use super::Uses;
use crate::ts::literals::unwrap_ast;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, AssignmentTarget, Expression, ObjectPropertyKind, Statement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use oxc_syntax::operator::{AssignmentOperator, LogicalOperator};

impl Uses<'_, '_> {
    // The next failing chunk replaces what this one stored.
    pub(super) fn overwrites(&self, stmt: &Statement<'_>) -> bool {
        // The code after the outermost chunk loop.
        let mut split = self.outer.split(|t| matches!(t, Tail::Loop { .. }));
        let after = split.next().unwrap_or_default();
        let outermost = self.outer.iter().find_map(|t| match t {
            Tail::Loop { stmt, .. } => Some(*stmt),
            _ => None,
        });
        outermost
            .filter(|_| self.in_scope)
            .is_some_and(|outer| overwrites(after, outer, stmt, self.pending, self.response))
    }
}

fn overwrites(
    after: &[Tail<'_, '_>],
    outermost: &Statement<'_>,
    stmt: &Statement<'_>,
    pending: &str,
    response: Option<&str>,
) -> bool {
    let Statement::ExpressionStatement(e) = stmt else {
        return false;
    };
    let Expression::AssignmentExpression(a) = unwrap_ast(&e.expression) else {
        return false;
    };
    let AssignmentTarget::AssignmentTargetIdentifier(target) = &a.left else {
        return false;
    };
    let id = target.name.as_str();
    let mut mentioned = Mentioned { id, count: 0 };
    mentioned.visit_statement(outermost);
    let mut tested = Tested { id, found: false };
    for tail in after {
        if let Tail::Body(body) | Tail::Finally(body) | Tail::Catch(body) = tail {
            body.iter().for_each(|s| tested.visit_statement(s));
        }
    }
    a.operator == AssignmentOperator::Assign
        && leftovers(&a.right, pending, response)
        && mentioned.count == 1
        && !tested.found
        && !leaves(outermost, e.span.end)
}

// `pending`, a field of it, or a copy.
fn leftovers(value: &Expression<'_>, pending: &str, response: Option<&str>) -> bool {
    let only = |e: &Expression<'_>| leftovers(e, pending, response);
    let field = |object: &Expression<'_>| {
        only(object) || response.is_some_and(|r| unwrap_ast(object).is_specific_id(r))
    };
    match unwrap_ast(value) {
        Expression::Identifier(v) => v.name == pending,
        Expression::StaticMemberExpression(m) => m.property.name != "length" && field(&m.object),
        Expression::ComputedMemberExpression(m) => field(&m.object),
        Expression::ObjectExpression(o) => matches!(o.properties.as_slice(),
            [ObjectPropertyKind::SpreadProperty(s)] if only(&s.argument)),
        Expression::ArrayExpression(a) => matches!(a.elements.as_slice(),
            [ArrayExpressionElement::SpreadElement(s)] if only(&s.argument)),
        // An empty fallback adds nothing.
        Expression::LogicalExpression(l) if l.operator == LogicalOperator::Coalesce => {
            only(&l.left) && is_empty(&l.right)
        }
        Expression::CallExpression(c) => match (unwrap_ast(&c.callee), c.arguments.as_slice()) {
            (Expression::Identifier(f), [arg]) if f.name == "structuredClone" => {
                arg.as_expression().is_some_and(only)
            }
            (Expression::StaticMemberExpression(m), args) if m.property.name == "slice" => {
                args.iter()
                    .all(|a| matches!(a, Argument::NumericLiteral(_)))
                    && only(&m.object)
            }
            _ => false,
        },
        _ => false,
    }
}

fn is_empty(value: &Expression<'_>) -> bool {
    matches!(unwrap_ast(value), Expression::ObjectExpression(o) if o.properties.is_empty())
        || matches!(unwrap_ast(value), Expression::ArrayExpression(a) if a.elements.is_empty())
}

struct Mentioned<'n> {
    id: &'n str,
    count: usize,
}

impl<'a> Visit<'a> for Mentioned<'_> {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.count += usize::from(id.name == self.id);
    }
    // A declaration in the loop counts too: the variable is not an outer one.
    fn visit_binding_identifier(&mut self, id: &oxc_ast::ast::BindingIdentifier<'a>) {
        self.count += 2 * usize::from(id.name == self.id);
    }
}

// Whether a condition reads `id`.
struct Tested<'n> {
    id: &'n str,
    found: bool,
}

impl<'a> Visit<'a> for Tested<'_> {
    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        let test = match stmt {
            Statement::IfStatement(i) => Some(&i.test),
            Statement::WhileStatement(w) => Some(&w.test),
            Statement::DoWhileStatement(w) => Some(&w.test),
            Statement::ForStatement(f) => f.test.as_ref(),
            Statement::SwitchStatement(s) => Some(&s.discriminant),
            _ => None,
        };
        self.found |= test.is_some_and(|t| mentions_id(t, self.id));
        walk::walk_statement(self, stmt);
    }

    fn visit_expression(&mut self, expr: &Expression<'a>) {
        let tests = match expr {
            Expression::BinaryExpression(_) | Expression::LogicalExpression(_) => true,
            Expression::ConditionalExpression(c) => mentions_id(&c.test, self.id),
            _ => false,
        };
        self.found |= tests && mentions_id(expr, self.id);
        walk::walk_expression(self, expr);
    }
}

// Whether the loop can end after `from`, so the next chunk never overwrites.
fn leaves(outermost: &Statement<'_>, from: u32) -> bool {
    struct Leaves(u32, bool);
    impl<'a> Visit<'a> for Leaves {
        fn visit_statement(&mut self, stmt: &Statement<'a>) {
            self.1 |= stmt.span().start >= self.0
                && matches!(
                    stmt,
                    Statement::BreakStatement(_)
                        | Statement::ReturnStatement(_)
                        | Statement::ThrowStatement(_)
                );
            walk::walk_statement(self, stmt);
        }
    }
    let mut found = Leaves(from, false);
    found.visit_statement(outermost);
    found.1
}
