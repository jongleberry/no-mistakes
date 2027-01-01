//! What the walk notes about the texts of variables, functions and queries.
use super::super::super::ScopeVisitor;
use super::super::inline_append::call_has_sentinel;
use super::super::BuilderTrace;
use super::{merged, whole_starts, DEPTH};
use crate::embedded::{placeholders, EmbeddedSqlCall, QueryStart};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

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
        pieces: bool,
    ) {
        let starts = self.starts_of(recovered, argument, pieces, Some(call.span.start));
        if !starts.is_empty() {
            let span = (call.span.start, call.span.end);
            self.query_starts.calls.insert(span, starts);
        }
    }

    /// Every way a query that was not read completely can be written. Empty when
    /// the other records say all that is known: `pieces` says that the walk keeps
    /// pieces of the query, and those of one written text are all of it.
    pub(in crate::embedded::walk) fn starts_of(
        &self,
        recovered: &EmbeddedSqlCall,
        argument: &Expression<'_>,
        pieces: bool,
        position: Option<u32>,
    ) -> Vec<QueryStart> {
        let read = !recovered.is_unanalyzable() && !call_has_sentinel(recovered);
        let known = pieces || recovered.sql_text.is_some() || !recovered.variants.is_empty();
        let one_text = !matches!(
            unwrap_ts_wrappers(argument),
            Expression::ConditionalExpression(_)
                | Expression::LogicalExpression(_)
                | Expression::Identifier(_)
                | Expression::CallExpression(_)
        );
        if let Expression::TemplateLiteral(template) = unwrap_ts_wrappers(argument) {
            // Only the first token is proven. Other policies still need
            // the body, so leave the remainder open.
            if !read && self.arrays.single_ctes.contains(&template.span) {
                return vec![QueryStart {
                    sql: "WITH".into(),
                    open: true,
                }];
            }
        }
        if self.head_calls_only || read || (known && one_text) {
            return Vec::new();
        }
        let starts = self
            .composed_start(argument, DEPTH, position)
            .unwrap_or_default();
        (starts.into_iter())
            .map(|start| QueryStart {
                sql: placeholders::publish_placeholders(start.sql),
                ..start
            })
            .collect()
    }
}
