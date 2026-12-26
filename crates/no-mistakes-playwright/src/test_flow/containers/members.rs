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
        self.member_path(receiver, &[key], called);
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
            Expression::ArrayExpression(array) if called => {
                self.array_member(&array.elements, path);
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
                    if called && method.kind == ObjectMethodKind::Get {
                        self.call_returns(&method.value, rest);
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
                    if called && matches_key(&field.key, key) =>
                {
                    self.selected_target(&field.value, rest.to_vec());
                }
                ObjectPropertyKind::SpreadProperty(spread) if called => {
                    self.selected_target(&spread.argument, path.to_vec());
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
                    if called && method.kind == MethodDefinitionKind::Get {
                        self.call_returns(&method.value, rest);
                    }
                }
                ClassElement::PropertyDefinition(field)
                    if called && field.r#static && matches_key(&field.key, key) =>
                {
                    if let Some(value) = &field.value {
                        self.selected_target(value, rest.to_vec());
                    }
                }
                _ => {}
            }
        }
    }

    fn array_member(&mut self, elements: &[ArrayExpressionElement<'ast>], path: &[Option<&str>]) {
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
                    self.selected_target(expr, rest.to_vec());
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
