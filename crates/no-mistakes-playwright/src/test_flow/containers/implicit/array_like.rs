use super::{Expression, ObjectPropertyKind, References};
use oxc_ast::ast::{ObjectMethodKind, PropertyKey};

fn iterator(key: &PropertyKey<'_>) -> bool {
    key.as_expression()
        .is_some_and(|expr| expr.is_specific_member_access("Symbol", "iterator"))
}

fn indexed(key: &PropertyKey<'_>, length: Option<f64>) -> bool {
    key.static_name().is_none_or(|name| {
        let Some(name) = name.as_str() else {
            return true;
        };
        name == "length"
            || name.parse::<u64>().is_ok_and(|index| {
                index.to_string() == name
                    && length.is_none_or(|limit| (index as f64) < limit.floor())
            })
    })
}

impl<'ast> References<'_, '_, 'ast> {
    pub(in crate::test_flow::containers) fn consume_array_input(
        &mut self,
        input: &Expression<'ast>,
    ) {
        self.iterate(input);
        if let Expression::ObjectExpression(object) = input.get_inner_expression() {
            if object.properties.iter().any(|item| match item {
                ObjectPropertyKind::MethodProperty(method) => {
                    iterator(&method.key) && method.kind == ObjectMethodKind::Method
                }
                ObjectPropertyKind::ObjectProperty(field) => {
                    iterator(&field.key)
                        && matches!(
                            field.value.get_inner_expression(),
                            Expression::FunctionExpression(_)
                                | Expression::ArrowFunctionExpression(_)
                        )
                }
                _ => false,
            }) {
                return;
            }
        }
        self.array_like(input);
    }

    pub(in crate::test_flow::containers) fn array_like(&mut self, input: &Expression<'ast>) {
        let Expression::ObjectExpression(object) = input.get_inner_expression() else {
            self.literal_member(input.get_inner_expression(), None, false);
            return;
        };
        let mut length = None;
        for item in &object.properties {
            if let ObjectPropertyKind::ObjectProperty(field) = item {
                if field.key.is_specific_static_name("length") {
                    self.coerce(&field.value);
                    if let Expression::NumericLiteral(number) = field.value.get_inner_expression() {
                        length = Some(number.value);
                    }
                }
            }
        }
        for item in super::super::members::effective_accessors(&object.properties) {
            if let ObjectPropertyKind::MethodProperty(method) = item {
                if method.kind == ObjectMethodKind::Get && indexed(&method.key, length) {
                    self.method_target(&method.value);
                }
            }
        }
    }
}
