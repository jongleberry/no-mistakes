use super::ScopeVisitor;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use crate::executor_detachment::invoked_reference;
use crate::forwarding::ForwardedKind;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference};
use oxc_span::GetSpan;

impl ScopeVisitor<'_> {
    pub(super) fn forwarded_inner_call(&self, call: &CallExpression<'_>) -> bool {
        let Some(name) = self
            .forwarded
            .inner_calls
            .get(&(call.span.start, call.span.end))
        else {
            return false;
        };
        matches!(
            self.forwarded
                .functions
                .get(name)
                .map(|summary| &summary.kind),
            Some(ForwardedKind::Reflect { .. })
        )
    }

    pub(super) fn forwarded_function_name(&self, call: &CallExpression<'_>) -> Option<String> {
        let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let name = callee.name.as_str();
        if self.lookup(name).is_some() || !self.forwarded.functions.contains_key(name) {
            return None;
        }
        Some(name.to_string())
    }

    pub(super) fn reject_forwarded_function(&mut self, name: &str) {
        self.forwarded.unproven.insert(name.to_string());
    }

    pub(super) fn note_forwarded_function_reference(&mut self, id: &IdentifierReference<'_>) {
        let name = id.name.as_str();
        if !self.forwarded.functions.contains_key(name) || self.lookup(name).is_some() {
            return;
        }
        let span = (id.span.start, id.span.end);
        if !self.executor_direct_refs.contains(&span) {
            self.reject_forwarded_function(name);
        }
    }

    pub(super) fn forwarded_function_call(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<(usize, String)> {
        let name = self.forwarded_function_name(call)?;
        if self.forwarded.written.contains(&name) {
            return None;
        }
        let summary = self.forwarded.functions.get(&name)?;
        if call.optional
            || call
                .arguments
                .iter()
                .any(|argument| argument.as_expression().is_none())
        {
            return None;
        }
        match &summary.kind {
            ForwardedKind::ExecutorParameter {
                executor,
                sql,
                parameters,
            } => {
                if call.arguments.len() != *parameters {
                    return None;
                }
                let argument = call.arguments.get(*executor)?.as_expression()?;
                if !self.proven_executor(argument) || self.namespace_expression(argument) {
                    return None;
                }
                // A wrapper function already records its own inner executor
                // applications; crediting the forwarded call as well would count
                // the same executions twice.
                if matches!(unwrap_ts_wrappers(argument), Expression::Identifier(id) if self.forwarded.wrappers.contains(id.name.as_str()))
                {
                    return None;
                }
                Some((*sql, name))
            }
            ForwardedKind::Reflect { root, method } => {
                let selected = self
                    .executor_options
                    .executor_names
                    .iter()
                    .any(|name| name == method)
                    || (self.executor_options.uses_legacy_executor_defaults()
                        && !self.configured_module.is_empty()
                        && matches!(method.as_str(), "query" | "read" | "write"));
                if call.arguments.is_empty()
                    || !selected
                    || !self.imported_namespace_names.contains_key(root)
                {
                    return None;
                }
                Some((0, name))
            }
        }
    }

    pub(super) fn push_forwarded_inner_obligation(&mut self, call: &CallExpression<'_>) {
        let inner = (call.span.start, call.span.end);
        if self.forwarded.obligation_spans.contains_key(&inner) {
            return;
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

    pub(super) fn discard_forwarded_obligations(&mut self) {
        self.discard_direct_forwarded_bodies();
        self.discard_forwarded_inner_obligations();
    }

    fn discard_forwarded_inner_obligations(&mut self) {
        let spans: crate::fx::FxHashSet<_> = self
            .forwarded
            .obligation_spans
            .iter()
            .filter(|(inner, _)| {
                let Some(name) = self.forwarded.inner_calls.get(*inner) else {
                    return false;
                };
                !self.forwarded.unproven.contains(name)
                    && !self.forwarded.written.contains(name)
                    && !self.forwarded.external.contains(name)
            })
            .map(|(_, target)| *target)
            .collect();
        if spans.is_empty()
            || self.calls.len() != self.call_spans.len()
            || (self.track_order && self.calls.len() != self.confirmed_order.len())
        {
            return;
        }
        let keep: Vec<_> = self
            .call_spans
            .iter()
            .map(|span| !spans.contains(span))
            .collect();
        let mut index = 0;
        self.calls.retain(|_| {
            let result = keep[index];
            index += 1;
            result
        });
        let mut index = 0;
        self.call_spans.retain(|_| {
            let result = keep[index];
            index += 1;
            result
        });
        if self.track_order {
            let mut index = 0;
            self.confirmed_order.retain(|_| {
                let result = keep[index];
                index += 1;
                result
            });
        }
    }
}
