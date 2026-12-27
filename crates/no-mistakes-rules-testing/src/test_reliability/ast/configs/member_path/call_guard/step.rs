use super::super::super::choices::Choice;
use super::super::super::constants::ReadConstants;
use super::super::guard::{expr_guard, stmt_may_exit_cached};
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};

pub(super) enum ExprStep<'ast> {
    Stmt(Span, bool),
    Guard(Choice<'ast>, Span),
    Pass(Span),
    Uncertain,
}

fn is_direct_stmt(parent: AstKind<'_>) -> bool {
    matches!(
        parent,
        AstKind::ExpressionStatement(_)
            | AstKind::ReturnStatement(_)
            | AstKind::ThrowStatement(_)
            | AstKind::VariableDeclaration(_)
            | AstKind::ExportDefaultDeclaration(_)
    )
}

fn is_header_stmt(parent: AstKind<'_>, child: Span) -> bool {
    match parent {
        AstKind::IfStatement(s) => s.test.span() == child,
        AstKind::WhileStatement(s) => s.test.span() == child,
        AstKind::ForOfStatement(s) => s.right.span() == child,
        AstKind::ForInStatement(s) => s.right.span() == child,
        AstKind::ForStatement(s) => {
            s.init.as_ref().is_some_and(|i| i.span() == child)
                || s.test.as_ref().is_some_and(|t| t.span() == child)
        }
        AstKind::SwitchStatement(s) => s.discriminant.span() == child,
        _ => false,
    }
}

fn is_direct_pass(parent: AstKind<'_>) -> bool {
    matches!(
        parent,
        AstKind::UnaryExpression(_)
            | AstKind::AwaitExpression(_)
            | AstKind::SequenceExpression(_)
            | AstKind::BinaryExpression(_)
            | AstKind::VariableDeclarator(_)
            | AstKind::ArrayExpression(_)
            | AstKind::ObjectProperty(_)
            | AstKind::ObjectExpression(_)
            | AstKind::SpreadElement(_)
            | AstKind::TemplateLiteral(_)
            | AstKind::TaggedTemplateExpression(_)
            | AstKind::NewExpression(_)
    )
}

fn is_guarded_pass(parent: AstKind<'_>, child: Span) -> bool {
    match parent {
        AstKind::CallExpression(c) => !c.optional,
        AstKind::StaticMemberExpression(m) => !m.optional,
        AstKind::ComputedMemberExpression(m) => !m.optional,
        AstKind::LogicalExpression(l) => l.left.span() == child,
        AstKind::ConditionalExpression(c) => c.test.span() == child,
        AstKind::AssignmentExpression(a) => !a.operator.is_logical(),
        _ => false,
    }
}

pub(super) fn step_expr<'ast>(
    rc: &ReadConstants<'_>,
    parent: AstKind<'ast>,
    child: Span,
) -> ExprStep<'ast> {
    if let Some(choice) = expr_guard(parent, child) {
        return ExprStep::Guard(choice, parent.span());
    }
    if is_direct_stmt(parent) || is_header_stmt(parent, child) {
        return ExprStep::Stmt(parent.span(), false);
    }
    if let AstKind::DoWhileStatement(s) = parent {
        if s.test.span() == child {
            return ExprStep::Stmt(s.span, stmt_may_exit_cached(rc, &s.body));
        }
    }
    if is_direct_pass(parent) || is_guarded_pass(parent, child) {
        return ExprStep::Pass(parent.span());
    }
    ExprStep::Uncertain
}
