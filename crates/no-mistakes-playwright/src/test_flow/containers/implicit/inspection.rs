use super::{
    resolve, Argument, ArrayExpressionElement, CallExpression, Expression, FxHashSet, GetSpan,
    ObjectPropertyKind, References,
};
use oxc_ast::ast::PropertyKey;

fn custom_key(key: &PropertyKey<'_>) -> bool {
    let Some(expr) = key.as_expression() else {
        return false;
    };
    match expr.get_inner_expression() {
        Expression::StaticMemberExpression(member) => member.property.name == "custom",
        Expression::CallExpression(call)
            if call.callee.is_specific_member_access("Symbol", "for") =>
        {
            matches!(call.arguments.first(), Some(Argument::StringLiteral(text)) if text.value == "nodejs.util.inspect.custom")
        }
        _ => false,
    }
}

impl<'ast> References<'_, '_, 'ast> {
    // String.raw reads a nested array-like, then converts each segment.
    pub(in crate::test_flow::containers) fn raw_template(&mut self, input: &Expression<'ast>) {
        let Expression::ObjectExpression(template) = input.get_inner_expression() else {
            return;
        };
        for item in &template.properties {
            let ObjectPropertyKind::ObjectProperty(field) = item else {
                continue;
            };
            if field.key.static_name().is_some_and(|name| name != "raw") {
                continue;
            }
            let raw = field.value.get_inner_expression();
            self.array_like(raw);
            self.string_hint(raw);
            if let Expression::ObjectExpression(object) = raw {
                for entry in &object.properties {
                    if let ObjectPropertyKind::ObjectProperty(segment) = entry {
                        self.string_hint(&segment.value);
                    }
                }
            }
        }
    }

    // Array.from falls back to reading length and indexed properties.
    pub(in crate::test_flow::containers) fn array_like(&mut self, input: &Expression<'ast>) {
        self.literal_member(input.get_inner_expression(), None, false);
        if let Expression::ObjectExpression(object) = input.get_inner_expression() {
            for item in &object.properties {
                if let ObjectPropertyKind::ObjectProperty(field) = item {
                    if field.key.is_specific_static_name("length") {
                        self.coerce(&field.value);
                    }
                }
            }
        }
    }

    // Node inspection can run a custom hook even without format placeholders.
    pub(in crate::test_flow::containers::implicit) fn custom_inspection(
        &self,
        call: &CallExpression<'ast>,
    ) -> bool {
        let mut pending: Vec<_> = call
            .arguments
            .iter()
            .filter_map(Argument::as_expression)
            .collect();
        let mut seen = FxHashSet::default();
        while let Some(value) = pending.pop() {
            let value = resolve(self.syntax, value);
            if !seen.insert(value.span().start) {
                continue;
            }
            match value {
                Expression::ArrayExpression(array) => {
                    pending.extend(
                        array
                            .elements
                            .iter()
                            .filter_map(ArrayExpressionElement::as_expression),
                    );
                }
                Expression::ObjectExpression(object) => {
                    for item in &object.properties {
                        match item {
                            ObjectPropertyKind::MethodProperty(method)
                                if custom_key(&method.key) =>
                            {
                                return true
                            }
                            ObjectPropertyKind::ObjectProperty(field) => {
                                if custom_key(&field.key) {
                                    return true;
                                }
                                pending.push(&field.value);
                            }
                            ObjectPropertyKind::SpreadProperty(spread) => {
                                pending.push(&spread.argument);
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        false
    }
}
