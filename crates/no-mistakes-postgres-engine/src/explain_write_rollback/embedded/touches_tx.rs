//! Check whether a loop or switch body mutates transaction state.
use super::flow::Analyzer;
use super::sql::{tx_action, SqlTxAction};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, CallExpression, Expression, Statement};
use oxc_ast_visit::{walk, Visit};
use crate::fx::FxHashSet;

pub(super) fn stmt_touches_tx(
    analyzer: &Analyzer<'_>,
    in_tx: &FxHashSet<u32>,
    stmt: &Statement<'_>,
) -> bool {
    let mut visitor = TxTouchVisitor {
        analyzer,
        in_tx,
        touched: false,
    };
    visitor.visit_statement(stmt);
    visitor.touched
}

pub(super) fn stmts_touch_tx(
    analyzer: &Analyzer<'_>,
    in_tx: &FxHashSet<u32>,
    stmts: &[Statement<'_>],
) -> bool {
    stmts.iter().any(|s| stmt_touches_tx(analyzer, in_tx, s))
}

struct TxTouchVisitor<'a, 'b> {
    analyzer: &'b Analyzer<'a>,
    in_tx: &'b FxHashSet<u32>,
    touched: bool,
}

impl<'a> Visit<'a> for TxTouchVisitor<'a, '_> {
    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
            if self
                .analyzer
                .lookup_binding(id.name.as_str())
                .is_some_and(|binding| self.in_tx.contains(&binding))
            {
                self.touched = true;
                return;
            }
        }
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.touched {
            return;
        }
        let span = (call.span.start, call.span.end);
        if self.analyzer.call_map.get(&span).is_some_and(|fact| {
            fact.sql_text
                .as_deref()
                .is_some_and(|sql| tx_action(sql) != SqlTxAction::None)
        }) {
            self.touched = true;
            return;
        }
        if let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) {
            if matches!(member.property.name.as_str(), "commit" | "rollback") {
                self.touched = true;
                return;
            }
        }
        walk::walk_call_expression(self, call);
    }
}
