use super::ScopeVisitor;
use crate::forwarding::ForwardedKind;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;

impl ScopeVisitor<'_> {
    /// A rejected shape with a proven executor still executes dynamically.
    pub(super) fn rejected_forwarded_executor_impl(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<String> {
        let name = self.forwarded_function_name(call)?;
        let summary = self.forwarded.functions.get(&name)?;
        let ForwardedKind::ExecutorParameter {
            executor,
            parameters,
            ..
        } = &summary.kind
        else {
            return None;
        };
        if self.forwarded.written.contains(&name) {
            return None;
        }
        self.forwarded_executor_name(call, *executor, *parameters)
    }

    fn forwarded_executor_name(
        &self,
        call: &CallExpression<'_>,
        executor: usize,
        parameters: usize,
    ) -> Option<String> {
        let invalid_shape = call.optional
            || call.arguments.len() != parameters
            || call
                .arguments
                .iter()
                .any(|argument| argument.as_expression().is_none());
        if !invalid_shape {
            return None;
        }
        if call
            .arguments
            .iter()
            .take(executor)
            .any(|argument| argument.as_expression().is_none())
        {
            return None;
        }
        let argument = call.arguments.get(executor)?.as_expression()?;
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
        let span = unwrap_ts_wrappers(argument).span();
        Some(self.source[span.start as usize..span.end as usize].to_string())
    }
}
