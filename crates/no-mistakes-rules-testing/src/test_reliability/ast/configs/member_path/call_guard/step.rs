use super::super::super::choices::Choice;
use super::super::guard::expr_guard;
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};

pub(super) enum ExprStep<'ast> {
    Stmt(Span),
    Guard(Choice<'ast>, Span),
    Pass(Span),
    Uncertain,
}

pub(super) fn step_expr(parent: AstKind<'_>, child: Span) -> ExprStep<'_> {
    if let Some(choice) = expr_guard(parent, child) {
        return ExprStep::Guard(choice, parent.span());
    }
    match parent {
        AstKind::ExpressionStatement(_)
        | AstKind::ReturnStatement(_)
        | AstKind::ThrowStatement(_)
        | AstKind::VariableDeclaration(_)
        | AstKind::ExportDefaultDeclaration(_) => ExprStep::Stmt(parent.span()),
        AstKind::IfStatement(s) if s.test.span() == child => ExprStep::Stmt(s.span),
        AstKind::WhileStatement(s) if s.test.span() == child => ExprStep::Stmt(s.span),
        AstKind::DoWhileStatement(s) if s.test.span() == child => ExprStep::Stmt(s.span),
        AstKind::ForOfStatement(s) if s.right.span() == child => ExprStep::Stmt(s.span),
        AstKind::ForInStatement(s) if s.right.span() == child => ExprStep::Stmt(s.span),
        AstKind::ForStatement(s)
            if s.init.as_ref().is_some_and(|i| i.span() == child)
                || s.test.as_ref().is_some_and(|t| t.span() == child) =>
        {
            ExprStep::Stmt(s.span)
        }
        AstKind::SwitchStatement(s) if s.discriminant.span() == child => ExprStep::Stmt(s.span),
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
        | AstKind::NewExpression(_) => ExprStep::Pass(parent.span()),
        AstKind::CallExpression(c) if !c.optional => ExprStep::Pass(c.span),
        AstKind::StaticMemberExpression(m) if !m.optional => ExprStep::Pass(m.span),
        AstKind::ComputedMemberExpression(m) if !m.optional => ExprStep::Pass(m.span),
        AstKind::LogicalExpression(l) if l.left.span() == child => ExprStep::Pass(l.span),
        AstKind::ConditionalExpression(c) if c.test.span() == child => ExprStep::Pass(c.span),
        AstKind::AssignmentExpression(a) if !a.operator.is_logical() => ExprStep::Pass(a.span),
        _ => ExprStep::Uncertain,
    }
}
