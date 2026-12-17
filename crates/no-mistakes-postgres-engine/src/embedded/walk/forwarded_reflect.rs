use super::ScopeVisitor;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use crate::executor_detachment::invoked_reference;
use crate::forwarding::ForwardedKind;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::CallExpression;
use oxc_span::GetSpan;

impl ScopeVisitor<'_> {
    pub(super) fn reflect_method_selected(&self, method: &str) -> bool {
        self.executor_options
            .executor_names
            .iter()
            .any(|name| name == method)
            || (self.executor_options.uses_legacy_executor_defaults()
                && !self.configured_module.is_empty()
                && matches!(method, "query" | "read" | "write"))
    }

    pub(super) fn reflect_executor_target(&self, root: &str, method: &str) -> bool {
        self.reflect_method_selected(method) && self.imported_namespace_names.contains_key(root)
    }

    /// Whether the reflect target's receiver is one the ordinary extractor
    /// recognizes as a database object beyond a direct namespace import, such
    /// as a configured alias.
    fn detached_reflect_receiver(&self, call: &CallExpression<'_>) -> bool {
        let target = invoked_reference(call).map(unwrap_ts_wrappers);
        let receiver = target.and_then(|target| {
            crate::executor_detachment::static_member(target).map(|(receiver, _)| receiver)
        });
        receiver.is_some_and(|receiver| {
            self.namespace_expression(receiver) || self.detached_query_receiver(receiver)
        })
    }

    pub(super) fn push_forwarded_inner_obligation(&mut self, call: &CallExpression<'_>) {
        let inner = (call.span.start, call.span.end);
        if self.forwarded.obligation_spans.contains_key(&inner) {
            return;
        }
        // A proxy whose receiver the ordinary extractor would never recognize
        // as a configured executor creates no SQL obligation at all; one the
        // extractor would treat as a detached executor reference keeps its
        // unresolved obligation even when the strict forwarding proof fails.
        if let Some(ForwardedKind::Reflect { root, method }) = self
            .forwarded
            .inner_calls
            .get(&inner)
            .and_then(|name| self.forwarded.functions.get(name))
            .map(|summary| &summary.kind)
        {
            if !self.reflect_method_selected(method) {
                return;
            }
            if !self.imported_namespace_names.contains_key(root)
                && !self.detached_reflect_receiver(call)
            {
                return;
            }
        }
        let target = invoked_reference(call).unwrap_or(&call.callee);
        let target = unwrap_ts_wrappers(target);
        let span = target.span();
        let key = (span.start, span.end);
        self.forwarded.obligation_spans.insert(inner, key);
        self.calls.push(EmbeddedSqlCall {
            line: byte_offset_to_line(self.source, span.start as usize),
            callee: self.source[span.start as usize..span.end as usize].to_owned(),
            kind: EmbeddedSqlKind::Dynamic,
            ..Default::default()
        });
        self.call_spans.push(key);
        if self.track_order {
            self.confirmed_order.push(self.next_seq);
        }
        self.next_seq += 1;
    }
}
