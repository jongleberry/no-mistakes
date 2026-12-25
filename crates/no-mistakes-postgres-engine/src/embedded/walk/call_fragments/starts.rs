//! How a query starts when the walk keeps no piece of it. Only the decision
//! whether an unread query matters to a rule reads this; it is no SQL to judge.
use super::super::ScopeVisitor;
use super::partial;
use crate::embedded::{placeholders, CallSqlFragment, CallSqlFragmentAssembly, EmbeddedSqlCall};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, LogicalOperator};

mod called;

const DEPTH: u8 = 8;

#[derive(Default)]
pub(in crate::embedded::walk) struct QueryStarts {
    /// By the scope and the name of a `const`.
    consts: FxHashMap<(usize, String), Vec<String>>,
    /// The functions with a `return` of which nothing is read.
    unread_returns: FxHashSet<(u32, String)>,
    /// By the span of the executor call.
    pub(in crate::embedded::walk) calls: FxHashMap<(u32, u32), Vec<String>>,
}

impl QueryStarts {
    pub(super) fn pop(&mut self, scope_index: usize, scope_id: Option<u32>) {
        self.consts.retain(|(scope, _), _| *scope != scope_index);
        self.unread_returns
            .retain(|(owner_scope, _)| Some(*owner_scope) != scope_id);
    }
}

/// The start of a text of which nothing is read.
fn unread() -> String {
    placeholders::internal_placeholder(1)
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

    pub(super) fn note_unread_return(&mut self, owner: &(u32, String), returned: &Expression<'_>) {
        let nothing = matches!(returned, Expression::NullLiteral(_));
        if !nothing && !returned.is_undefined() {
            self.query_starts.unread_returns.insert(owner.clone());
        }
    }

    /// `pieces` says that the walk keeps pieces of the query. They leave out what
    /// is not read, so only an unread arm or `return` is noted beside them.
    pub(in crate::embedded::walk) fn note_query_start(
        &mut self,
        call: &CallExpression<'_>,
        recovered: &EmbeddedSqlCall,
        argument: &Expression<'_>,
        pieces: bool,
    ) {
        let known = pieces || recovered.sql_text.is_some() || !recovered.variants.is_empty();
        let may_leave_out = matches!(
            unwrap_ts_wrappers(argument),
            Expression::ConditionalExpression(_)
                | Expression::LogicalExpression(_)
                | Expression::Identifier(_)
                | Expression::CallExpression(_)
        );
        if self.head_calls_only || (known && !may_leave_out) {
            return;
        }
        if let Some(starts) = self.composed_start(argument, DEPTH) {
            if known && !starts.contains(&unread()) {
                return;
            }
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
                let mut starts = self.arm_start(&choice.consequent, depth);
                starts.extend(self.arm_start(&choice.alternate, depth));
                Some(starts)
            }
            Expression::LogicalExpression(logic) if logic.operator != LogicalOperator::And => {
                let mut starts = self.arm_start(&logic.left, depth);
                starts.extend(self.arm_start(&logic.right, depth));
                Some(starts)
            }
            Expression::Identifier(id) => {
                let key = (self.lookup_scope(&id.name)?, id.name.to_string());
                self.query_starts.consts.get(&key).cloned()
            }
            Expression::CallExpression(call) => match unwrap_ts_wrappers(&call.callee) {
                Expression::Identifier(callee) => {
                    let owner = self.plain_key(&callee.name);
                    let unread_return = self.query_starts.unread_returns.contains(&owner);
                    unread_return.then(|| vec![unread()])
                }
                _ => self.called_start(call, depth),
            },
            text @ (Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::TaggedTemplateExpression(_)
            | Expression::BinaryExpression(_)) => {
                whole_starts(&partial::expr_fragments(self, text, None, None))
            }
            _ => None,
        }
    }

    /// How a query starts when it is this arm of a choice. An arm that is not read
    /// may be any statement, so the other arms do not stand for it.
    fn arm_start(&self, arm: &Expression<'_>, depth: u8) -> Vec<String> {
        let traces = &self.call_fragment_state;
        let traced = || match unwrap_ts_wrappers(arm) {
            Expression::Identifier(id) => {
                let key = (self.lookup_scope(&id.name)?, id.name.to_string());
                whole_starts(&traces.builders.get(&key)?.fragments)
            }
            Expression::CallExpression(call) => match unwrap_ts_wrappers(&call.callee) {
                Expression::Identifier(callee) => {
                    let owner = self.plain_key(&callee.name);
                    whole_starts(&traces.function_returns.get(&owner)?.fragments)
                }
                _ => None,
            },
            member @ Expression::StaticMemberExpression(_) => {
                whole_starts(&partial::expr_fragments(self, member, None, None))
            }
            _ => None,
        };
        (self.composed_start(arm, depth).or_else(traced)).unwrap_or_else(|| vec![unread()])
    }
}

/// The starts in `pieces`, without the pieces that follow one.
fn whole_starts(pieces: &[CallSqlFragment]) -> Option<Vec<String>> {
    let starts: Vec<String> = (pieces.iter())
        .filter(|piece| {
            piece.append_site.is_none()
                && !piece.deferred_append
                && piece.assembly != CallSqlFragmentAssembly::TrailingPiece
        })
        .map(|piece| piece.sql.clone())
        .collect();
    (!starts.is_empty()).then_some(starts)
}
