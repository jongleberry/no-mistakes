use super::{
    expressions, write_targets, AssignmentExpression, CallbackEscape, Expression, ImportCollector,
    ObjectPropertyKind, ValueExpression, WrittenMemberValue,
};

impl ImportCollector {
    pub(in crate::extract) fn note_callback_escape(
        &mut self,
        span: oxc_span::Span,
        offset: u32,
        expression: &Expression<'_>,
    ) {
        self.note_callback_value(span, offset, expression, false);
    }

    pub(in crate::extract) fn note_callback_store(
        &mut self,
        span: oxc_span::Span,
        expression: &Expression<'_>,
    ) {
        let opaque = callback_store_is_opaque(expression);
        self.note_callback_value(span, span.end, expression, opaque);
    }

    pub(in crate::extract) fn note_callback_member_write(
        &mut self,
        assignment: &AssignmentExpression<'_>,
    ) {
        if !self.collect_value_flow
            || self
                .unreachable_value_binding_after
                .is_some_and(|cutoff| assignment.span.end >= cutoff)
        {
            return;
        }
        let targets = write_targets::targets(&assignment.left);
        if targets.iter().all(|(_, members, _)| members.is_empty()) {
            return;
        }
        let value = self.callback_escape_value(&assignment.right);
        if !may_carry_callback(&value) {
            return;
        }
        let owner = self.current_function_id();
        for (full_name, members, _) in targets {
            let Some(first_member) = members.first() else {
                continue;
            };
            let base = full_name.split('.').next().unwrap_or(full_name.as_str());
            let Some(scope) = self.callee_binding_scope(base) else {
                continue;
            };
            self.value_flow
                .callbacks
                .written_member_values
                .entry((scope, base.to_string()))
                .or_default()
                .push(WrittenMemberValue {
                    owner,
                    offset: assignment.span.end,
                    member: first_member.clone(),
                    value: value.clone(),
                });
        }
    }

    fn note_callback_value(
        &mut self,
        span: oxc_span::Span,
        offset: u32,
        expression: &Expression<'_>,
        opaque: bool,
    ) {
        if !self.collect_value_flow
            || self
                .unreachable_value_binding_after
                .is_some_and(|cutoff| offset >= cutoff)
        {
            return;
        }
        let value = self.callback_escape_value(expression);
        if opaque || may_carry_callback(&value) {
            let escapes = self
                .value_flow
                .callbacks
                .escapes
                .entry(self.current_function_id())
                .or_default();
            let entry = CallbackEscape {
                start: span.start,
                end: span.end,
                offset,
                line: super::super::import_line_at(&self.line_starts, span.start as usize),
                value,
                opaque,
            };
            if escapes.last().is_some_and(|last| last.offset > offset) {
                let index = escapes.partition_point(|existing| existing.offset <= offset);
                escapes.insert(index, entry);
            } else {
                escapes.push(entry);
            }
        }
    }
}

fn callback_store_is_opaque(expression: &Expression<'_>) -> bool {
    match expressions::unwrap_value_wrappers(expression) {
        Expression::ObjectExpression(object) => object.properties.iter().any(|property| {
            matches!(
                property,
                ObjectPropertyKind::SpreadProperty(spread)
                    if !matches!(
                        expressions::unwrap_value_wrappers(&spread.argument),
                        Expression::ObjectExpression(_)
                    ) || callback_store_is_opaque(&spread.argument)
            )
        }),
        Expression::ArrayExpression(array) => array.elements.iter().any(|element| {
            matches!(
                element,
                oxc_ast::ast::ArrayExpressionElement::SpreadElement(_)
            ) || element
                .as_expression()
                .is_some_and(callback_store_is_opaque)
        }),
        Expression::ConditionalExpression(value) => {
            callback_store_is_opaque(&value.consequent)
                || callback_store_is_opaque(&value.alternate)
        }
        Expression::LogicalExpression(value) => {
            callback_store_is_opaque(&value.left) || callback_store_is_opaque(&value.right)
        }
        Expression::SequenceExpression(sequence) => sequence
            .expressions
            .last()
            .is_none_or(callback_store_is_opaque),
        Expression::Identifier(_) | Expression::StaticMemberExpression(_) => false,
        Expression::ComputedMemberExpression(member) => {
            write_targets::static_key(&member.expression).is_none()
        }
        expression => !expression.is_literal(),
    }
}

pub(super) fn may_carry_callback(value: &ValueExpression) -> bool {
    if let ValueExpression::Awaited(inner) = value {
        return may_carry_callback(inner);
    }
    matches!(
        value,
        ValueExpression::Named { .. }
            | ValueExpression::Callable(_)
            | ValueExpression::Member(..)
            | ValueExpression::Object(..)
            | ValueExpression::OpenObject(..)
            | ValueExpression::Array(_)
            | ValueExpression::Either(..)
            | ValueExpression::ShortCircuit(..)
            | ValueExpression::Nullish(..)
            | ValueExpression::Default(..)
            | ValueExpression::Call(..)
    )
}
