impl ImportCollector {
    fn record_table_plain_value(&mut self, scope: usize, name: &str, init: &Expression<'_>) {
        if self.is_plain_data(init) {
            self.table_calls
                .facts
                .known_values
                .entry(scope)
                .or_default()
                .insert(name.to_string(), ValueExpression::Scalar(true));
        }
    }

    fn record_table_const_value(
        &mut self,
        scope: usize,
        name: &str,
        init: &Expression<'_>,
    ) -> bool {
        let unwrapped = crate::syntax_helpers::unwrap_ts_wrappers(init);
        if let Expression::NewExpression(new) = unwrapped {
            let made = ValueExpression::Call(new.span.start, new.span.end);
            self.table_calls
                .facts
                .known_values
                .entry(scope)
                .or_default()
                .insert(name.to_string(), made);
            return true;
        }
        if let Some((expression, object)) = self.table_object(init) {
            self.table_calls
                .facts
                .getters
                .extend(object_getters(object));
            let mut value = self.callback_escape_value(expression);
            if mark_literals(object, &mut value) {
                self.table_calls
                    .facts
                    .known_values
                    .entry(scope)
                    .or_default()
                    .insert(name.to_string(), value);
            }
            return true;
        }
        if let Expression::ArrayExpression(array) = unwrapped {
            let mut value = self.callback_escape_value(unwrapped);
            if mark_array_literals(array, &mut value) {
                self.table_calls
                    .facts
                    .known_values
                    .entry(scope)
                    .or_default()
                    .insert(name.to_string(), value);
            }
            return true;
        }
        false
    }

    fn record_table_array_receiver(
        &mut self,
        call: &CallExpression<'_>,
        callback: &Expression<'_>,
    ) {
        if !self.collects_table_calls()
            || !matches!(
                callback,
                Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
            )
        {
            return;
        }
        let Some(object) = iteration_object(call) else {
            return;
        };
        let unwrapped = crate::syntax_helpers::unwrap_ts_wrappers(object);
        let Expression::ArrayExpression(array) = unwrapped else {
            return;
        };
        let mut value = self.callback_escape_value(unwrapped);
        if mark_array_literals(array, &mut value) {
            self.table_calls
                .facts
                .array_receivers
                .insert((call.span.start, call.span.end), value);
        }
    }
}

fn mark_array_literals(
    array: &oxc_ast::ast::ArrayExpression<'_>,
    value: &mut ValueExpression,
) -> bool {
    let ValueExpression::Array(fields) = value else {
        return false;
    };
    let mut marked = false;
    for (index, element) in array.elements.iter().enumerate() {
        let Some(member) = element
            .as_expression()
            .map(crate::syntax_helpers::unwrap_ts_wrappers)
        else {
            continue;
        };
        marked |= mark_field(fields, &index.to_string(), member);
    }
    marked
}
