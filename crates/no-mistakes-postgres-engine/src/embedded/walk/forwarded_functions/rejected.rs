use super::ScopeVisitor;
use crate::forwarding::ForwardedKind;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, ArrayExpressionElement, CallExpression, Expression};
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
        let argument = positional_argument(call, executor)?;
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

fn positional_argument<'a>(
    call: &'a CallExpression<'a>,
    position: usize,
) -> Option<&'a Expression<'a>> {
    let mut runtime_position = 0;
    for argument in &call.arguments {
        if let Some(expression) = argument.as_expression() {
            if runtime_position == position {
                return Some(expression);
            }
            runtime_position += 1;
            continue;
        }
        let Argument::SpreadElement(spread) = argument else {
            return None;
        };
        let expressions = fixed_spread_elements(&spread.argument, 0)?;
        if let Some(expression) = position
            .checked_sub(runtime_position)
            .and_then(|index| expressions.get(index))
        {
            return *expression;
        }
        runtime_position += expressions.len();
    }
    None
}

fn fixed_spread_elements<'a>(
    expression: &'a Expression<'a>,
    depth: usize,
) -> Option<Vec<Option<&'a Expression<'a>>>> {
    const MAX_DEPTH: usize = 16;
    const MAX_ELEMENTS: usize = 32;
    if depth >= MAX_DEPTH {
        return None;
    }
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(expression) else {
        return None;
    };
    if array.elements.len() > MAX_ELEMENTS {
        return None;
    }
    let mut expressions = Vec::new();
    for element in &array.elements {
        match element {
            ArrayExpressionElement::SpreadElement(spread) => {
                expressions.extend(fixed_spread_elements(&spread.argument, depth + 1)?)
            }
            _ => expressions.push(element.as_expression()),
        }
        if expressions.len() > MAX_ELEMENTS {
            return None;
        }
    }
    Some(expressions)
}
