//! Every way a query can be written that the walk does not read completely. Only
//! the decision whether an unread query matters to a rule reads this; it is no
//! SQL to judge.
use super::super::ScopeVisitor;
use super::partial;
use crate::embedded::helpers::finalize::starts::marked;
use crate::embedded::{placeholders, CallSqlFragment, CallSqlFragmentAssembly, QueryStart};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, LogicalOperator};

mod called;
mod notes;
pub(in crate::embedded::walk) use notes::QueryStarts;

const DEPTH: u8 = 8;
/// More ways than this to write one query are not kept.
const MAX_STARTS: usize = 64;
/// A longer text that is joined from parts is not kept.
const MAX_JOINED: usize = 64 * 1024;

/// A text of which nothing is read.
fn unread() -> QueryStart {
    QueryStart {
        bind_rows_only: false,
        sql: placeholders::internal_placeholder(1),
        open: true,
    }
}

/// Each way once. A constant can choose between two uses of the one before it, so
/// the list could double at every declaration. Over the limit nothing is known.
fn merged(starts: impl IntoIterator<Item = QueryStart>) -> Vec<QueryStart> {
    let mut merged = Vec::new();
    for start in starts {
        if merged.contains(&start) {
            continue;
        }
        if merged.len() == MAX_STARTS {
            return vec![unread()];
        }
        merged.push(start);
    }
    merged
}

impl ScopeVisitor<'_> {
    /// Every way the text of `expr` can be written, or `None` when one is not known.
    fn composed_start(
        &self,
        expr: &Expression<'_>,
        depth: u8,
        position: Option<u32>,
    ) -> Option<Vec<QueryStart>> {
        let depth = depth.checked_sub(1)?;
        match unwrap_ts_wrappers(expr) {
            Expression::ConditionalExpression(choice) => {
                let first = self
                    .arm_start(&choice.consequent, depth, position)
                    .into_iter();
                Some(merged(first.chain(self.arm_start(
                    &choice.alternate,
                    depth,
                    position,
                ))))
            }
            Expression::LogicalExpression(logic) if logic.operator != LogicalOperator::And => {
                let first = self.arm_start(&logic.left, depth, position).into_iter();
                Some(merged(first.chain(self.arm_start(
                    &logic.right,
                    depth,
                    position,
                ))))
            }
            Expression::Identifier(id) => {
                if position.is_some_and(|position| self.is_written(id.name.as_str(), position)) {
                    return None;
                }
                let key = (self.lookup_scope(&id.name)?, id.name.to_string());
                self.query_starts.texts.get(&key).cloned()
            }
            Expression::CallExpression(call) => match unwrap_ts_wrappers(&call.callee) {
                Expression::Identifier(callee) => {
                    let owner = self.plain_key(&callee.name);
                    self.query_starts.returns.get(&owner).cloned()
                }
                _ => self.called_start(call, depth, position),
            },
            text @ (Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::TaggedTemplateExpression(_)
            | Expression::BinaryExpression(_)) => {
                // A tag makes a builder, which other code may append to.
                let open = matches!(text, Expression::TaggedTemplateExpression(_));
                whole_starts(&partial::expr_fragments(self, text, None, None), open)
            }
            _ => None,
        }
    }

    /// How a query is written when it is this arm of a choice. An arm that is not
    /// read may be any statement, so the other arms do not stand for it.
    fn arm_start(&self, arm: &Expression<'_>, depth: u8, position: Option<u32>) -> Vec<QueryStart> {
        (self.composed_start(arm, depth, position))
            .or_else(|| self.traced_start(arm))
            .or_else(|| self.recovered_start(arm))
            .unwrap_or_else(|| vec![unread()])
    }

    /// The first text of a variable or a function that is built in steps.
    fn traced_start(&self, expr: &Expression<'_>) -> Option<Vec<QueryStart>> {
        let state = &self.call_fragment_state;
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => {
                let key = (self.lookup_scope(&id.name)?, id.name.to_string());
                whole_starts(&state.builders.get(&key)?.fragments, true)
            }
            Expression::CallExpression(call) => match unwrap_ts_wrappers(&call.callee) {
                Expression::Identifier(callee) => {
                    let owner = self.plain_key(&callee.name);
                    whole_starts(&state.function_returns.get(&owner)?.fragments, true)
                }
                _ => None,
            },
            member @ Expression::StaticMemberExpression(_) => {
                whole_starts(&partial::expr_fragments(self, member, None, None), false)
            }
            _ => None,
        }
    }

    /// The texts of a name or a member that can hold only known ones.
    fn recovered_start(&self, expr: &Expression<'_>) -> Option<Vec<QueryStart>> {
        let expr = unwrap_ts_wrappers(expr);
        if !matches!(expr, Expression::Identifier(_)) && !expr.is_member_expression() {
            return None;
        }
        let texts = self.recover_variants(expr)?;
        let known = !texts.is_empty() && texts.iter().all(|text| !text.variants_truncated);
        known.then(|| {
            let start = |sql: &str| QueryStart {
                bind_rows_only: false,
                sql: marked(sql),
                open: true,
            };
            texts.iter().map(|text| start(&text.sql)).collect()
        })
    }
}

/// The texts in `pieces`, without the pieces that follow one.
fn whole_starts(pieces: &[CallSqlFragment], open: bool) -> Option<Vec<QueryStart>> {
    let starts: Vec<QueryStart> = (pieces.iter())
        .filter(|piece| {
            piece.append_site.is_none()
                && !piece.deferred_append
                && piece.assembly != CallSqlFragmentAssembly::TrailingPiece
        })
        .map(|piece| QueryStart {
            bind_rows_only: false,
            sql: piece.sql.clone(),
            open,
        })
        .collect();
    (!starts.is_empty()).then_some(starts)
}

#[cfg(test)]
mod tests;
