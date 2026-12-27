use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{Expression, IfStatement, Statement};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::BinaryOperator;

pub(crate) fn visit_if<'a>(visitor: &mut QueueVisitor<'a>, stmt: &IfStatement<'a>) {
    let spans = guarded_inequality_spans(visitor, stmt);
    visitor.guarded_inequalities.extend(spans.iter().copied());
    visitor.visit_expression(&stmt.test);
    for span in spans {
        visitor.guarded_inequalities.remove(&span);
    }
    visitor.visit_statement(&stmt.consequent);
    if let Some(alternate) = &stmt.alternate {
        visitor.visit_statement(alternate);
    }
}

pub(super) fn guarded_inequality_spans(
    visitor: &QueueVisitor<'_>,
    stmt: &IfStatement<'_>,
) -> Vec<u32> {
    if !exits_without_work(&stmt.consequent) {
        return Vec::new();
    }
    let Expression::BinaryExpression(binary) = stmt.test.get_inner_expression() else {
        return Vec::new();
    };
    if !matches!(
        binary.operator,
        BinaryOperator::Inequality | BinaryOperator::StrictInequality
    ) {
        return Vec::new();
    }
    super::compares_tracked_job(visitor, binary)
        .then_some(binary.span.start)
        .into_iter()
        .collect()
}

fn exits_without_work(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::ReturnStatement(ret) => ret.argument.is_none(),
        Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(block) => {
            let [only] = block.body.as_slice() else {
                return false;
            };
            exits_without_work(only)
        }
        _ => false,
    }
}
