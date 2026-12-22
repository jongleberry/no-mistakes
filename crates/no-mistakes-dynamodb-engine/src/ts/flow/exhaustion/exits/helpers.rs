use crate::flow_index::FlowIndex;
use crate::native_retry::Path;
use crate::ts::literals::unwrap_ast;
use oxc_ast::ast::{Expression, ForStatementLeft, Statement, VariableDeclarationKind};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, LogicalOperator, UnaryOperator};

#[derive(Clone, Copy)]
pub(super) struct Targets {
    pub(super) next: Path,
    pub(super) thrown: Path,
    pub(super) broken: Path,
    pub(super) continued: Path,
}

pub(super) fn reject(flow: &FlowIndex, callee: &Expression<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = unwrap_ast(callee) else {
        return false;
    };
    member.property.name == "reject" && flow.timers.global(unwrap_ast(&member.object), "Promise")
}

fn length_of(flow: &FlowIndex, expr: &Expression<'_>, id: &str) -> bool {
    let Expression::StaticMemberExpression(m) = unwrap_ast(expr) else {
        return false;
    };
    if m.property.name != "length" {
        return false;
    }
    let obj = unwrap_ast(&m.object);
    obj.is_specific_id(id)
        || matches!(obj, Expression::CallExpression(c)
            if matches!(unwrap_ast(&c.callee), Expression::StaticMemberExpression(keys)
                if keys.property.name == "keys" && flow.timers.global(&keys.object, "Object"))
            && matches!(c.arguments.as_slice(), [arg]
                if arg.as_expression().is_some_and(|e| unwrap_ast(e).is_specific_id(id))))
}

pub(super) fn nonempty(flow: &FlowIndex, test: &Expression<'_>, id: &str) -> bool {
    match unwrap_ast(test) {
        Expression::Identifier(v) => v.name == id,
        Expression::LogicalExpression(e) if e.operator == LogicalOperator::And => {
            nonempty(flow, &e.left, id) && nonempty(flow, &e.right, id)
        }
        Expression::BinaryExpression(e)
            if matches!(
                e.operator,
                BinaryOperator::GreaterThan
                    | BinaryOperator::StrictInequality
                    | BinaryOperator::Inequality
            ) && matches!(unwrap_ast(&e.right), Expression::NumericLiteral(n) if n.value == 0.) =>
        {
            length_of(flow, &e.left, id)
        }
        _ => false,
    }
}

pub(super) fn empty(flow: &FlowIndex, test: &Expression<'_>, id: &str) -> bool {
    match unwrap_ast(test) {
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => {
            unwrap_ast(&u.argument).is_specific_id(id)
        }
        Expression::LogicalExpression(e) if e.operator == LogicalOperator::Or => {
            empty(flow, &e.left, id) && empty(flow, &e.right, id)
        }
        Expression::BinaryExpression(e)
            if matches!(
                e.operator,
                BinaryOperator::StrictEquality | BinaryOperator::Equality
            ) && matches!(unwrap_ast(&e.right), Expression::NumericLiteral(n) if n.value == 0.) =>
        {
            length_of(flow, &e.left, id)
        }
        _ => false,
    }
}

pub(super) fn scopes_pending(stmt: &Statement<'_>, pending_decl: Option<usize>) -> bool {
    let Some(decl) = pending_decl else {
        return false;
    };
    let span = stmt.span();
    if decl < span.start as usize || decl >= span.end as usize {
        return false;
    }
    let mut finder = BlockDeclFinder {
        target: decl,
        found: false,
    };
    finder.visit_statement(stmt);
    finder.found
}

struct BlockDeclFinder {
    target: usize,
    found: bool,
}

impl<'a> Visit<'a> for BlockDeclFinder {
    fn visit_variable_declaration(&mut self, decl: &oxc_ast::ast::VariableDeclaration<'a>) {
        if matches!(
            decl.kind,
            VariableDeclarationKind::Let | VariableDeclarationKind::Const
        ) && decl
            .declarations
            .iter()
            .any(|d| d.id.span().start as usize == self.target)
        {
            self.found = true;
            return;
        }
        walk::walk_variable_declaration(self, decl);
    }
}

pub(super) fn replaces(
    stmt: &Statement<'_>,
    pending: &str,
    pending_decl: Option<usize>,
    retry_start: usize,
) -> bool {
    if pending_decl.is_some_and(|d| d >= stmt.span().start as usize && d < retry_start)
        && scopes_pending(stmt, pending_decl)
    {
        return true;
    }
    let (header, body) = match stmt {
        Statement::ForOfStatement(f) => (
            left_assigns(&f.left, pending) && !mentions_id(&f.right, pending),
            &f.body,
        ),
        Statement::ForInStatement(f) => (
            left_assigns(&f.left, pending) && !mentions_id(&f.right, pending),
            &f.body,
        ),
        Statement::ForStatement(f) => (false, &f.body),
        Statement::WhileStatement(w) => (false, &w.body),
        Statement::DoWhileStatement(w) => (false, &w.body),
        _ => return false,
    };
    header || replaces_in_stmt(body, pending, retry_start)
}

fn left_assigns(left: &ForStatementLeft<'_>, pending: &str) -> bool {
    left.as_assignment_target()
        .and_then(|t| t.get_identifier_name())
        .is_some_and(|id| id == pending)
}

fn replaces_in_stmt(stmt: &Statement<'_>, pending: &str, retry_start: usize) -> bool {
    match stmt {
        Statement::BlockStatement(b) => replaces_in_list(&b.body, pending, retry_start),
        Statement::TryStatement(t) => replaces_in_list(&t.block.body, pending, retry_start),
        _ => false,
    }
}

fn replaces_in_list(body: &[Statement<'_>], pending: &str, retry_start: usize) -> bool {
    for stmt in body {
        let span = stmt.span();
        if span.start as usize >= retry_start {
            break;
        }
        if span.end as usize >= retry_start {
            return replaces_in_stmt(stmt, pending, retry_start);
        }
        let replaced = match stmt {
            Statement::ExpressionStatement(e) => {
                matches!(unwrap_ast(&e.expression), Expression::AssignmentExpression(a)
                    if a.operator == AssignmentOperator::Assign
                        && a.left.get_identifier_name().is_some_and(|id| id == pending)
                        && !mentions_id(&a.right, pending))
            }
            Statement::VariableDeclaration(v) => v.declarations.iter().any(|d| {
                d.id.get_binding_identifier()
                    .is_some_and(|id| id.name == pending)
                    && d.init.as_ref().is_none_or(|e| !mentions_id(e, pending))
            }),
            _ => false,
        };
        if replaced {
            return true;
        }
    }
    false
}

fn mentions_id(expr: &Expression<'_>, target: &str) -> bool {
    struct Finder<'a>(&'a str, bool);
    impl<'a> Visit<'a> for Finder<'_> {
        fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
            self.1 |= id.name == self.0;
        }
    }
    let mut f = Finder(target, false);
    f.visit_expression(expr);
    f.1
}
