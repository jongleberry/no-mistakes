mod arrays;
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Access {
    Read,
    Call,
    Write,
}
mod getters;
pub(super) use getters::getters;
mod writes;
use super::References;
use crate::test_flow::{syntax, CallbackKind, CallbackParamUse};
use oxc_ast::ast::{
    ArrayExpressionElement, ClassElement, ComputedMemberExpression, Expression, Function,
    MethodDefinitionKind, ObjectMethodKind, ObjectPropertyKind, PropertyKey,
};
pub(super) use writes::effective_accessors;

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
    if key
        .as_expression()
        .is_some_and(|expr| expr.is_specific_member_access("Symbol", "iterator"))
    {
        return name.is_none_or(|name| name == "Symbol.iterator");
    }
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
        self.member_path(
            base,
            &path,
            if called { Access::Call } else { Access::Read },
        );
    }

    // Selection walks from the outer call towards the literal. Consume keys
    // in reverse so only the selected leaf is considered invoked.
    pub(super) fn member_path(
        &mut self,
        receiver: &Expression<'ast>,
        path: &[Option<&str>],
        access: Access,
    ) {
        if access == Access::Write && path.len() == 1 {
            self.setter(receiver, path[0]);
            return;
        }
        match receiver {
            Expression::ObjectExpression(object) => {
                self.object_member(&object.properties, path, access);
            }
            Expression::ClassExpression(class) => self.class_member(&class.body.body, path, access),
            Expression::ArrayExpression(array) if access != Access::Read || path.len() > 1 => {
                self.array_member(&array.elements, path, access);
            }
            _ => {}
        }
    }

    fn object_member(
        &mut self,
        properties: &[ObjectPropertyKind<'ast>],
        path: &[Option<&str>],
        access: Access,
    ) {
        let (key, rest) = selection(path);
        for item in effective_accessors(properties) {
            match item {
                ObjectPropertyKind::MethodProperty(method)
                    if matches_key(&method.key, key)
                        && (method.kind == ObjectMethodKind::Get
                            || (access == Access::Call
                                && method.kind == ObjectMethodKind::Method)) =>
                {
                    self.method_target(&method.value);
                    if (access != Access::Read || !rest.is_empty())
                        && method.kind == ObjectMethodKind::Get
                    {
                        self.follow_returns(&method.value, rest, access);
                    }
                }
                ObjectPropertyKind::ObjectProperty(field)
                    if !field.key.is_computed()
                        && !field.shorthand
                        && field.key.is_specific_static_name("__proto__")
                        && !writes::shadows(properties, key) =>
                {
                    self.descend(&field.value, path, access);
                }
                ObjectPropertyKind::ObjectProperty(field)
                    if (access != Access::Read || !rest.is_empty())
                        && matches_key(&field.key, key) =>
                {
                    self.descend(&field.value, rest, access);
                }
                ObjectPropertyKind::SpreadProperty(spread)
                    if access != Access::Read || !rest.is_empty() =>
                {
                    self.descend(&spread.argument, path, access);
                }
                _ => {}
            }
        }
    }

    fn class_member(
        &mut self,
        elements: &[ClassElement<'ast>],
        path: &[Option<&str>],
        access: Access,
    ) {
        let (key, rest) = selection(path);
        for item in elements {
            match item {
                ClassElement::MethodDefinition(method)
                    if method.r#static
                        && matches_key(&method.key, key)
                        && (method.kind == MethodDefinitionKind::Get
                            || (access == Access::Call
                                && method.kind == MethodDefinitionKind::Method)) =>
                {
                    self.method_target(&method.value);
                    if (access != Access::Read || !rest.is_empty())
                        && method.kind == MethodDefinitionKind::Get
                    {
                        self.follow_returns(&method.value, rest, access);
                    }
                }
                ClassElement::PropertyDefinition(field)
                    if (access != Access::Read || !rest.is_empty())
                        && field.r#static
                        && matches_key(&field.key, key) =>
                {
                    if let Some(value) = &field.value {
                        self.descend(value, rest, access);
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
        access: Access,
    ) {
        if access == Access::Call {
            self.selected_target(value, rest.to_vec());
        } else {
            self.member_path(value.get_inner_expression(), rest, access);
        }
    }
}
