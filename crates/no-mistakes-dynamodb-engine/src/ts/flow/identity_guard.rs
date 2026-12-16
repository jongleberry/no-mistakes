use super::super::{control_flow::name, literals::unwrap_ast};
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{Expression, IfStatement, Statement};
use oxc_syntax::operator::BinaryOperator;

impl FlowIndex {
    pub(super) fn excluded_origin_for_delete(&self, stmt: &IfStatement<'_>) -> Option<usize> {
        if self.current.is_some() {
            return None;
        }
        let Expression::BinaryExpression(test) = unwrap_ast(&stmt.test) else {
            return None;
        };
        if test.operator != BinaryOperator::StrictInequality {
            return None;
        }
        let left = name(&test.left)?;
        let right = name(&test.right)?;
        let selected = directly_deleted_cursor(&stmt.consequent)?;
        let other = if selected == left {
            right
        } else if selected == right {
            left
        } else {
            return None;
        };
        match self.binding(&other) {
            Some(Binding::Call(call)) => Some(call),
            _ => None,
        }
    }
}

fn directly_deleted_cursor(stmt: &Statement<'_>) -> Option<String> {
    // No intervening statement may change either reference before the deletion.
    let statement = match stmt {
        Statement::BlockStatement(block) => {
            let [statement] = block.body.as_slice() else {
                return None;
            };
            statement
        }
        statement => statement,
    };
    let Statement::ExpressionStatement(statement) = statement else {
        return None;
    };
    let Expression::UnaryExpression(unary) = unwrap_ast(&statement.expression) else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = unwrap_ast(&unary.argument) else {
        return None;
    };
    if !unary.operator.is_delete() || member.property.name != "LastEvaluatedKey" {
        return None;
    }
    name(&member.object)
}
