//! How a query starts when the walk keeps no piece of it. Only the decision
//! whether an unread query matters to a rule reads this; it is no SQL to judge.
use super::super::ScopeVisitor;
use super::partial;
use crate::embedded::{placeholders, CallSqlFragmentAssembly, EmbeddedSqlCall};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, LogicalOperator};

const DEPTH: u8 = 8;

#[derive(Default)]
pub(in crate::embedded::walk) struct QueryStarts {
    /// By the scope and the name of a `const`.
    consts: FxHashMap<(usize, String), Vec<String>>,
    /// By the span of the executor call.
    pub(in crate::embedded::walk) calls: FxHashMap<(u32, u32), Vec<String>>,
}

impl QueryStarts {
    pub(super) fn pop(&mut self, scope_index: usize) {
        self.consts.retain(|(scope, _), _| *scope != scope_index);
    }
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn note_const_start(
        &mut self,
        scope_index: usize,
        name: &str,
        init: &Expression<'_>,
    ) {
        if self.head_calls_only {
            return;
        }
        if let Some(starts) = self.composed_start(init, DEPTH) {
            let key = (scope_index, name.to_string());
            self.query_starts.consts.insert(key, starts);
        }
    }

    pub(in crate::embedded::walk) fn note_query_start(
        &mut self,
        call: &CallExpression<'_>,
        recovered: &EmbeddedSqlCall,
        argument: &Expression<'_>,
    ) {
        let nothing_known = recovered.sql_text.is_none() && recovered.variants.is_empty();
        if self.head_calls_only || !nothing_known {
            return;
        }
        if let Some(starts) = self.composed_start(argument, DEPTH) {
            let starts = starts.into_iter().map(placeholders::publish_placeholders);
            let span = (call.span.start, call.span.end);
            self.query_starts.calls.insert(span, starts.collect());
        }
    }

    /// Every way the text of `expr` can start, or `None` when one is not known.
    fn composed_start(&self, expr: &Expression<'_>, depth: u8) -> Option<Vec<String>> {
        let depth = depth.checked_sub(1)?;
        match unwrap_ts_wrappers(expr) {
            Expression::ConditionalExpression(choice) => {
                let mut starts = self.composed_start(&choice.consequent, depth)?;
                starts.extend(self.composed_start(&choice.alternate, depth)?);
                Some(starts)
            }
            Expression::LogicalExpression(logic) if logic.operator != LogicalOperator::And => {
                let mut starts = self.composed_start(&logic.left, depth)?;
                starts.extend(self.composed_start(&logic.right, depth)?);
                Some(starts)
            }
            Expression::Identifier(id) => {
                let key = (self.lookup_scope(&id.name)?, id.name.to_string());
                self.query_starts.consts.get(&key).cloned()
            }
            Expression::CallExpression(call) => self.called_start(call, depth),
            text @ (Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::TaggedTemplateExpression(_)
            | Expression::BinaryExpression(_)) => {
                let starts: Vec<String> = (partial::expr_fragments(self, text, None, None))
                    .into_iter()
                    .filter(|piece| piece.assembly != CallSqlFragmentAssembly::TrailingPiece)
                    .map(|piece| piece.sql)
                    .collect();
                (!starts.is_empty()).then_some(starts)
            }
            _ => None,
        }
    }

    /// The start of `text.trim()` and of `[first, …].filter(Boolean).join(…)`.
    fn called_start(&self, call: &CallExpression<'_>, depth: u8) -> Option<Vec<String>> {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        match member.property.name.as_str() {
            "trim" | "trimStart" | "trimEnd" => self.composed_start(&member.object, depth),
            "join" => {
                let Expression::ArrayExpression(list) = without_filter(&member.object) else {
                    return None;
                };
                let first = list.elements.first()?.as_expression()?;
                let mut starts = self.composed_start(first, depth)?;
                for start in &mut starts {
                    // The next part starts the text when this one is empty.
                    if start.trim().is_empty() {
                        return None;
                    }
                    start.push(' ');
                    start.push_str(&placeholders::internal_placeholder(1));
                }
                Some(starts)
            }
            _ => None,
        }
    }
}

/// `list` in `list.filter(Boolean)`, which leaves out only empty parts.
fn without_filter<'a, 'b>(expr: &'b Expression<'a>) -> &'b Expression<'a> {
    let expr = unwrap_ts_wrappers(expr);
    if let Expression::CallExpression(call) = expr {
        if let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) {
            let boolean = |argument: &Expression<'_>| matches!(argument, Expression::Identifier(id) if id.name == "Boolean");
            let only = call.arguments.first().filter(|_| call.arguments.len() == 1);
            if member.property.name == "filter"
                && (only.and_then(|argument| argument.as_expression())).is_some_and(boolean)
            {
                return unwrap_ts_wrappers(&member.object);
            }
        }
    }
    expr
}
