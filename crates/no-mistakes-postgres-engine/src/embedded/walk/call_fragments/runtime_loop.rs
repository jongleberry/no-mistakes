use super::ScopeVisitor;
use crate::embedded::CallSqlFragment;
use oxc_ast::ast::CallExpression;
use oxc_span::GetSpan;

impl ScopeVisitor<'_> {
    pub(super) fn runtime_loop_append(
        &self,
        key: &(usize, String),
        receiver: &str,
        decl_depth: (usize, usize),
        param_builder: bool,
    ) -> bool {
        self.call_fragment_state
            .runtime_for_of_scopes
            .last()
            .is_some_and(|(loop_scope, outer_depth)| {
                key.0 < *loop_scope && decl_depth.1 <= *outer_depth
            })
            && !self.append_crosses_function(receiver)
            && (self.call_fragment_state.builders.contains_key(key) || param_builder)
    }
}

/// Returns false when the append adds nothing the rule must track.
pub(super) fn keep_unknown(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    added: &mut Vec<CallSqlFragment>,
    runtime_append: bool,
) -> bool {
    if added.is_empty() && runtime_append {
        added.push(unknown_fragment(visitor, call));
    }
    !added.is_empty()
}

/// An executed loop append with no recoverable SQL; the rule reports it per `unanalyzableSql`.
pub(super) fn unknown_fragment(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
) -> CallSqlFragment {
    let line = no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
        visitor.source,
        call.span.start as usize,
    );
    CallSqlFragment {
        sql: String::new(),
        line,
        span: (call.span().start, call.span().end),
        context_sql: None,
        append_site: Some(call.span.start),
        deferred_append: false,
        assembly: Default::default(),
        source_origins: Default::default(),
        preceding_tokens: None,
    }
}
