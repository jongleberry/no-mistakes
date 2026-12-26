mod getters;
pub(super) use getters::getters;
mod writes;
use super::References;
use crate::test_flow::{syntax, CallbackKind, CallbackParamUse};
use oxc_ast::ast::{
    ArrayExpressionElement, ClassElement, ComputedMemberExpression, Expression, Function,
    MethodDefinitionKind, ObjectMethodKind, ObjectPropertyKind, PropertyKey,
};

pub(super) fn computed_key<'a>(member: &'a ComputedMemberExpression<'_>) -> Option<&'a str> {
    match member.expression.get_inner_expression() {
        Expression::NumericLiteral(number) => number.raw.as_deref(),
        Expression::StringLiteral(text) => text.value.as_str(),
        _ => None,
    }
}

fn selection<'a, 'b>(path: &'a [Option<&'b str>]) -> (Option<&'b str>, &'a [Option<&'b str>]) {
    path.split_last()
        .map_or((None, &[]), |(key, rest)| (*key, rest))
}

fn matches_key(key: &PropertyKey<'_>, name: Option<&str>) -> bool {
    name.is_none_or(|name| key.static_name().is_none_or(|key| key == name))
}

impl<'ast> References<'_, '_, 'ast> {
    pub(super) fn inline_target(&mut self, start: u32, usage: CallbackParamUse) {
        self.execution.invoke(start);
        if usage.unawaited || usage.kind.without_event() >= CallbackKind::PendingOp {
            self.facts.references.invokes_inline = true;
            self.facts.operations.invokes_inline = true;
        }
    }

    pub(super) fn method_target(&mut self, method: &Function<'ast>) {
        self.inline_target(
            method.span.start,
            syntax::method_use(method, self.syntax.semantic),
        );
    }

    // Reading a getter runs it. Ordinary methods and fields need a call.
    pub(super) fn literal_member(
        &mut self,
        receiver: &Expression<'ast>,
        key: Option<&str>,
        called: bool,
    ) {
        let mut path = vec![key];
        let mut base = receiver;
        while let Some(member) = base.as_member_expression() {
            path.push(member.static_property_name().and_then(|name| name.as_str()));
            base = member.object().get_inner_expression();
        }
        self.member_path(base, &path, called);
    }

    // Selection walks from the outer call towards the literal. Consume keys
    // in reverse so only the selected leaf is considered invoked.
    pub(super) fn member_path(
        &mut self,
        receiver: &Expression<'ast>,
        path: &[Option<&str>],
        called: bool,
    ) {
        match receiver {
            Expression::ObjectExpression(object) => {
                self.object_member(&object.properties, path, called);
            }
            Expression::ClassExpression(class) => self.class_member(&class.body.body, path, called),
            Expression::ArrayExpression(array) if called || path.len() > 1 => {
                self.array_member(&array.elements, path, called);
            }
            _ => {}
        }
    }

    fn object_member(
        &mut self,
        properties: &[ObjectPropertyKind<'ast>],
        path: &[Option<&str>],
        called: bool,
    ) {
        let (key, rest) = selection(path);
        for item in properties {
            match item {
                ObjectPropertyKind::MethodProperty(method)
                    if matches_key(&method.key, key)
                        && (method.kind == ObjectMethodKind::Get
                            || (called && method.kind == ObjectMethodKind::Method)) =>
                {
                    self.method_target(&method.value);
                    if (called || !rest.is_empty()) && method.kind == ObjectMethodKind::Get {
                        self.follow_returns(&method.value, rest, called);
                    }
                }
                ObjectPropertyKind::ObjectProperty(field)
                    if !field.key.is_computed()
                        && !field.shorthand
                        && field.key.is_specific_static_name("__proto__") =>
                {
                    if called {
                        self.selected_target(&field.value, path.to_vec());
                    } else {
                        self.member_path(field.value.get_inner_expression(), path, false);
                    }
                }
                ObjectPropertyKind::ObjectProperty(field)
                    if (called || !rest.is_empty()) && matches_key(&field.key, key) =>
                {
                    self.descend(&field.value, rest, called);
                }
                ObjectPropertyKind::SpreadProperty(spread) if called || !rest.is_empty() => {
                    self.descend(&spread.argument, path, called);
                }
                _ => {}
            }
        }
    }

    fn class_member(
        &mut self,
        elements: &[ClassElement<'ast>],
        path: &[Option<&str>],
        called: bool,
    ) {
        let (key, rest) = selection(path);
        for item in elements {
            match item {
                ClassElement::MethodDefinition(method)
                    if method.r#static
                        && matches_key(&method.key, key)
                        && (method.kind == MethodDefinitionKind::Get
                            || (called && method.kind == MethodDefinitionKind::Method)) =>
                {
                    self.method_target(&method.value);
                    if (called || !rest.is_empty()) && method.kind == MethodDefinitionKind::Get {
                        self.follow_returns(&method.value, rest, called);
                    }
                }
                ClassElement::PropertyDefinition(field)
                    if (called || !rest.is_empty())
                        && field.r#static
                        && matches_key(&field.key, key) =>
                {
                    if let Some(value) = &field.value {
                        self.descend(value, rest, called);
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn descend(
        &mut self,
        value: &Expression<'ast>,
        rest: &[Option<&str>],
        called: bool,
    ) {
        if called {
            self.selected_target(value, rest.to_vec());
        } else {
            self.member_path(value.get_inner_expression(), rest, false);
        }
    }

    fn array_member(
        &mut self,
        elements: &[ArrayExpressionElement<'ast>],
        path: &[Option<&str>],
        called: bool,
    ) {
        let (key, rest) = selection(path);
        // A named array method does not invoke the stored elements.
        let mut selected = match key {
            None => None,
            Some(name) => {
                let Ok(index) = name.parse::<usize>() else {
                    return;
                };
                Some(index)
            }
        };
        for (index, item) in elements.iter().enumerate() {
            if let ArrayExpressionElement::SpreadElement(spread) = item {
                selected = None;
                self.record_target(&spread.argument);
            } else if selected.is_none_or(|wanted| wanted == index) {
                if let Some(expr) = item.as_expression() {
                    self.descend(expr, rest, called);
                }
            }
        }
    }
}
