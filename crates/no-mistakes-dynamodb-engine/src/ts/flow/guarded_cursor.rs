mod return_alias;

use super::super::literals::unwrap_ast;
use crate::flow_index::FlowIndex;
use oxc_ast::{
    ast::{AssignmentTarget, BindingPattern, Expression, Statement, VariableDeclarationKind},
    AstKind,
};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::{AssignmentOperator, UnaryOperator};

fn cursor_default<'s>(stmt: &'s Statement<'_>) -> Option<&'s str> {
    let Statement::ExpressionStatement(stmt) = stmt else {
        return None;
    };
    let Expression::AssignmentExpression(expr) = unwrap_ast(&stmt.expression) else {
        return None;
    };
    let AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left else {
        return None;
    };
    if !matches!(
        expr.operator,
        AssignmentOperator::LogicalNullish | AssignmentOperator::LogicalOr
    ) {
        return None;
    }
    matches!(unwrap_ast(&expr.right), Expression::StaticMemberExpression(m)
        if m.property.name == "LastEvaluatedKey" && matches!(m.object, Expression::Identifier(_)))
    .then(|| id.name.as_str())
}

fn guarded_local<'s>(prev: &'s Statement<'_>, stmt: &Statement<'_>) -> Option<&'s str> {
    let Statement::IfStatement(branch) = stmt else {
        return None;
    };
    let Statement::VariableDeclaration(decl) = prev else {
        return None;
    };
    let [item] = decl.declarations.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(local) = &item.id else {
        return None;
    };
    let Expression::UnaryExpression(test) = unwrap_ast(&branch.test) else {
        return None;
    };
    (decl.kind == VariableDeclarationKind::Let
        && branch.alternate.is_none()
        && matches!(branch.consequent, Statement::ContinueStatement(_))
        && test.operator == UnaryOperator::LogicalNot
        && matches!(unwrap_ast(&test.argument), Expression::Identifier(id) if id.name == local.name))
        .then(|| local.name.as_str())
}

#[derive(Default)]
struct Effects {
    writes: bool,
    escapes: bool,
}

impl<'a> Visit<'a> for Effects {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        self.writes |= matches!(
            kind,
            AstKind::AssignmentExpression(_)
                | AstKind::UpdateExpression(_)
                | AstKind::ForInStatement(_)
                | AstKind::ForOfStatement(_)
        );
        // A hoisted closure or direct eval can change the local across a call or await.
        self.escapes |= matches!(
            kind,
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) | AstKind::Class(_)
        ) || matches!(kind, AstKind::IdentifierReference(id) if id.name == "eval");
    }
}

impl FlowIndex {
    pub(in crate::ts) fn visit_guarded_statements(&mut self, body: &[Statement<'_>]) {
        let mut skipped = Vec::new();
        if self.current.is_some() && body.iter().any(|stmt| cursor_default(stmt).is_some()) {
            let mut effects = Effects::default();
            let mut truthy = None;
            for (index, stmt) in body.iter().enumerate() {
                effects.writes = false;
                effects.visit_statement(stmt);
                if effects.escapes {
                    skipped.clear();
                    break;
                }
                if truthy.is_some() && truthy == cursor_default(stmt) {
                    skipped.push(index);
                } else if effects.writes {
                    truthy = None;
                } else if index > 0 && truthy.is_none() {
                    truthy = guarded_local(&body[index - 1], stmt);
                }
            }
        }
        let mut skipped = skipped.into_iter().peekable();
        for (index, stmt) in body.iter().enumerate() {
            if skipped.next_if_eq(&index).is_none() {
                let alias = index
                    .checked_sub(2)
                    .and_then(|start| self.guarded_return_alias(&body[start..=index]));
                self.visit_statement(stmt);
                if let Statement::ForStatement(f) = stmt {
                    self.record_exhaustion(f, &body[index + 1..]);
                }
                if let Some(alias) = alias {
                    self.returnable_cursor_aliases.remove(&alias);
                }
            }
        }
    }
}
