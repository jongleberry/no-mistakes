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
        match receiver {
            Expression::ObjectExpression(object) => {
                self.object_member(&object.properties, key, called);
            }
            Expression::ClassExpression(class) => self.class_member(&class.body.body, key, called),
            Expression::ArrayExpression(array) if called => self.array_member(&array.elements, key),
            _ => {}
        }
    }

    pub(super) fn check_write(&mut self, target: &oxc_ast::ast::SimpleAssignmentTarget<'ast>) {
        if self.execution.deferred() {
            return;
        }
        if let Some(member) = target.as_member_expression() {
            self.setter(
                member.object(),
                member.static_property_name().and_then(|name| name.as_str()),
            );
        }
    }

    pub(super) fn setter(&mut self, receiver: &Expression<'ast>, key: Option<&str>) {
        match receiver.get_inner_expression() {
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    if let ObjectPropertyKind::MethodProperty(method) = property {
                        if method.kind == ObjectMethodKind::Set && matches_key(&method.key, key) {
                            self.method_target(&method.value);
                        }
                    }
                }
            }
            Expression::ClassExpression(class) => {
                for item in &class.body.body {
                    if let ClassElement::MethodDefinition(method) = item {
                        if method.r#static
                            && method.kind == MethodDefinitionKind::Set
                            && matches_key(&method.key, key)
                        {
                            self.method_target(&method.value);
                        }
                    }
                }
            }
            _ => self.record_target(receiver),
        }
    }

    fn object_member(
        &mut self,
        properties: &[ObjectPropertyKind<'ast>],
        key: Option<&str>,
        called: bool,
    ) {
        for item in properties {
            match item {
                ObjectPropertyKind::MethodProperty(method)
                    if matches_key(&method.key, key)
                        && (method.kind == ObjectMethodKind::Get
                            || (called && method.kind == ObjectMethodKind::Method)) =>
                {
                    self.method_target(&method.value);
                }
                ObjectPropertyKind::ObjectProperty(field)
                    if called && matches_key(&field.key, key) =>
                {
                    self.record_target(&field.value);
                }
                ObjectPropertyKind::SpreadProperty(spread) if called => {
                    self.selected_target(&spread.argument, key);
                }
                _ => {}
            }
        }
    }

    fn class_member(&mut self, elements: &[ClassElement<'ast>], key: Option<&str>, called: bool) {
        for item in elements {
            match item {
                ClassElement::MethodDefinition(method)
                    if method.r#static
                        && matches_key(&method.key, key)
                        && (method.kind == MethodDefinitionKind::Get
                            || (called && method.kind == MethodDefinitionKind::Method)) =>
                {
                    self.method_target(&method.value);
                }
                ClassElement::PropertyDefinition(field)
                    if called && field.r#static && matches_key(&field.key, key) =>
                {
                    if let Some(value) = &field.value {
                        self.record_target(value);
                    }
                }
                _ => {}
            }
        }
    }

    fn array_member(&mut self, elements: &[ArrayExpressionElement<'ast>], key: Option<&str>) {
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
                    self.record_target(expr);
                }
            }
        }
    }
}

// A getter is deferred at object creation, but its body executes on a read.
// Collect its calls separately so returning or storing a function stays inert.
pub(super) fn getters<'ast>(
    syntax: &super::Syntax<'_, 'ast>,
    expr: &Expression<'ast>,
) -> Option<Box<super::ContainerReferences>> {
    use oxc_ast_visit::Visit;
    let Expression::ObjectExpression(object) = expr else {
        return None;
    };
    let mut visitor = References {
        syntax,
        facts: super::ContainerFacts::default(),
        operation_depth: 0,
        await_depth: 0,
        execution: super::execution::Execution::default(),
    };
    for property in &object.properties {
        if let ObjectPropertyKind::MethodProperty(method) = property {
            if method.kind == ObjectMethodKind::Get {
                if let Some(body) = &method.value.body {
                    visitor.visit_function_body(body);
                }
            }
        }
    }
    let refs = visitor.facts.operations;
    (refs.invokes_inline || !refs.invoked_bindings.is_empty()).then(|| Box::new(refs))
}
