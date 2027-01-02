//! What the walk notes about the texts of variables, functions and queries.
use super::super::super::ScopeVisitor;
use super::super::inline_append::call_has_sentinel;
use super::super::BuilderTrace;
use super::{merged, whole_starts, DEPTH};
use crate::embedded::{placeholders, tags, CallSqlFragment, EmbeddedSqlCall, QueryStart};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;

#[derive(Default)]
pub(in crate::embedded::walk) struct QueryStarts {
    /// By the scope and the name of a `const`, a `let` or `var` string
    /// initializer, or the `text` of an object.
    pub(super) texts: FxHashMap<(usize, String), Vec<QueryStart>>,
    /// Every `return` of a local function.
    pub(super) returns: FxHashMap<(u32, String), Vec<QueryStart>>,
    /// By the span of the executor call.
    pub(in crate::embedded::walk) calls: FxHashMap<(u32, u32), Vec<QueryStart>>,
}

impl QueryStarts {
    pub(in crate::embedded::walk::call_fragments) fn pop(
        &mut self,
        scope_index: usize,
        scope_id: Option<u32>,
    ) {
        self.texts.retain(|(scope, _), _| *scope != scope_index);
        self.returns
            .retain(|(owner_scope, _), _| Some(*owner_scope) != scope_id);
    }

    /// The name holds another value now.
    pub(in crate::embedded::walk::call_fragments) fn forget(
        &mut self,
        text: &(usize, String),
        function: &(u32, String),
    ) {
        self.texts.remove(text);
        self.returns.remove(function);
    }

    /// Something was added to the text.
    pub(in crate::embedded::walk::call_fragments) fn grow(&mut self, text: &(usize, String)) {
        for start in self.texts.get_mut(text).into_iter().flatten() {
            start.open = true;
        }
    }
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn note_text_start(
        &mut self,
        scope_index: usize,
        name: &str,
        init: &Expression<'_>,
    ) {
        if self.head_calls_only {
            return;
        }
        if let Some(starts) = self.composed_start(init, DEPTH, None) {
            let key = (scope_index, name.to_string());
            self.query_starts.texts.insert(key, starts);
        }
    }

    /// `trace` has the pieces that the walk keeps of the returned text.
    pub(in crate::embedded::walk::call_fragments) fn note_return_start(
        &mut self,
        owner: &(u32, String),
        returned: &Expression<'_>,
        trace: Option<&BuilderTrace>,
    ) {
        let returned = unwrap_ts_wrappers(returned);
        let starts = match (trace, returned) {
            (Some(trace), Expression::StringLiteral(_) | Expression::TemplateLiteral(_)) => {
                whole_starts(&trace.fragments, false)
            }
            (Some(trace), _) => (self.composed_start(returned, DEPTH, None))
                .or_else(|| whole_starts(&trace.fragments, true)),
            (None, Expression::NullLiteral(_)) => None,
            (None, _) if returned.is_undefined() => None,
            (None, _) => Some(self.arm_start(returned, DEPTH, None)),
        };
        let Some(starts) = starts else {
            return;
        };
        let known = self.query_starts.returns.entry(owner.clone()).or_default();
        *known = merged(std::mem::take(known).into_iter().chain(starts));
    }

    pub(in crate::embedded::walk) fn note_query_start(
        &mut self,
        call: &CallExpression<'_>,
        recovered: &EmbeddedSqlCall,
        argument: &Expression<'_>,
        pieces: &[CallSqlFragment],
    ) {
        let starts = match self.arrays.values_start(argument) {
            Some(start) if recovered.is_unanalyzable() => vec![start],
            _ => self.starts_of(recovered, argument, pieces, Some(call.span.start)),
        };
        if !starts.is_empty() {
            let span = (call.span.start, call.span.end);
            self.query_starts.calls.insert(span, starts);
        }
    }

    /// Return starts that add information to an incomplete query. Even for
    /// one known template, a proven bind tuple list can fill the first hole
    /// while retaining the suffix. A single CTE alone proves only an open WITH.
    pub(in crate::embedded::walk) fn starts_of(
        &self,
        recovered: &EmbeddedSqlCall,
        argument: &Expression<'_>,
        pieces: &[CallSqlFragment],
        position: Option<u32>,
    ) -> Vec<QueryStart> {
        let read = !recovered.is_unanalyzable() && !call_has_sentinel(recovered);
        if read {
            return Vec::new();
        }
        let known =
            !pieces.is_empty() || recovered.sql_text.is_some() || !recovered.variants.is_empty();
        let one_text = !matches!(
            unwrap_ts_wrappers(argument),
            Expression::ConditionalExpression(_)
                | Expression::LogicalExpression(_)
                | Expression::Identifier(_)
                | Expression::CallExpression(_)
        );
        let starts = if self.head_calls_only {
            Vec::new()
        } else if known && one_text {
            self.with_rows(argument, pieces).into_iter().collect()
        } else {
            self.composed_start(argument, DEPTH, position)
                .unwrap_or_default()
        };
        // Prefer the recovered suffix when both proofs apply.
        if starts.is_empty()
            && matches!(unwrap_ts_wrappers(argument), Expression::TemplateLiteral(template) if self.arrays.single_ctes.contains(&template.span))
        {
            return vec![QueryStart {
                bind_rows_only: false,
                sql: "WITH".into(),
                open: true,
            }];
        }
        (starts.into_iter())
            .map(|start| QueryStart {
                sql: placeholders::publish_placeholders(start.sql),
                ..start
            })
            .collect()
    }

    /// Fill only the first generated hole of this untagged template. Keep the
    /// entire suffix so a later statement or upsert still gets checked.
    fn with_rows(
        &self,
        argument: &Expression<'_>,
        pieces: &[CallSqlFragment],
    ) -> Option<QueryStart> {
        let Expression::TemplateLiteral(template) = unwrap_ts_wrappers(argument) else {
            return None;
        };
        let Expression::Identifier(id) = unwrap_ts_wrappers(template.expressions.first()?) else {
            return None;
        };
        let name = id.name.as_str();
        // A second raw interpolation could contain a statement of its own.
        if !self.arrays.row_prefixes.contains(&id.span)
            || self.is_written(name, id.span.start)
            || !template
                .expressions
                .iter()
                .skip(1)
                .all(|hole| self.arrays.is_number(hole.span()))
        {
            return None;
        }
        let key = (self.lookup_scope(name)?, name.to_string());
        let [start] = self.query_starts.texts.get(&key)?.as_slice() else {
            return None;
        };
        let [piece] = pieces else { return None };
        let before = tags::quasi_text(template.quasis.first()?, false);
        let after = piece
            .sql
            .strip_prefix(before.as_ref())?
            .strip_prefix(&placeholders::internal_placeholder(1))?;
        Some(QueryStart {
            bind_rows_only: false,
            sql: format!("{before}{}{after}", start.sql),
            open: start.open,
        })
    }
}
