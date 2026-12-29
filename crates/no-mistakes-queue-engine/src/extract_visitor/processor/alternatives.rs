use super::QueueVisitor;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use oxc_syntax::operator::LogicalOperator;

/// Only value arms can supply the processor. The condition isn't a callback.
pub(crate) fn arms<'b, 'a>(
    expr: &'b Expression<'a>,
) -> Option<impl Iterator<Item = &'b Expression<'a>>> {
    let (first, second) = match expr.get_inner_expression() {
        Expression::ConditionalExpression(branch) => (&branch.consequent, Some(&branch.alternate)),
        Expression::LogicalExpression(branch)
            if matches!(
                branch.operator,
                LogicalOperator::Or | LogicalOperator::Coalesce
            ) =>
        {
            (
                &branch.left,
                (!branch.left.get_inner_expression().is_function()).then_some(&branch.right),
            )
        }
        _ => return None,
    };
    Some(std::iter::once(first).chain(second))
}

impl QueueVisitor<'_> {
    pub(super) fn note_alternatives(&mut self, expr: &Expression<'_>, worker: u32) -> bool {
        let Some(pair) = arms(expr) else { return false };
        if let Expression::LogicalExpression(branch) = expr.get_inner_expression() {
            if branch.left.get_inner_expression().is_function() {
                self.workers.dead.push(branch.right.span());
            }
        }
        for arm in pair {
            let arm = arm.get_inner_expression();
            if self.note_alternatives(arm, worker) {
                continue;
            }
            let span = arm.span();
            let body = if arm.is_function() {
                // Claim each inline parameter separately, including renamed jobs.
                self.processor_spans.push((span.start, span.end, worker));
                Some(span.start)
            } else {
                self.processor_consts.local_bodies.get(&span.start).copied()
            };
            if let Some(body) = body {
                self.workers
                    .alternatives
                    .entry(worker)
                    .or_default()
                    .push(body);
            } else if let Some(module) = self.module_reference(arm) {
                self.workers
                    .imported
                    .entry(worker)
                    .or_default()
                    .push(module);
            } else {
                self.workers.unread.insert(worker);
            }
        }
        true
    }
}
