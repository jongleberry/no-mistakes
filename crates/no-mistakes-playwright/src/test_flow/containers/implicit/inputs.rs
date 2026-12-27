use super::super::{conversions::Conversion, ContainerReferences};
use super::{
    resolve, ArrayExpressionElement, ContainerFacts, Expression, ObjectPropertyKind, References,
    Syntax,
};
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Function, FunctionBody, ReturnStatement,
};
use oxc_ast_visit::Visit;

pub(in crate::test_flow) fn loop_source<'ast>(
    syntax: &Syntax<'_, 'ast>,
    value: &Expression<'ast>,
) -> ContainerReferences {
    let mut visitor = References {
        syntax,
        operation_depth: 0,
        await_depth: 0,
        execution: Default::default(),
        facts: ContainerFacts::default(),
    };
    if !matches!(resolve(syntax, value), Expression::ArrayExpression(_)) {
        visitor.iterate(value);
    }
    visitor.visit_expression(value);
    visitor.facts.references
}

impl<'ast> References<'_, '_, 'ast> {
    // Entry objects need not be arrays. Only positions 0 and 1 are read,
    // and only the first value undergoes property-key conversion.
    pub(in crate::test_flow::containers) fn entry_keys(&mut self, input: &Expression<'ast>) {
        let Expression::ArrayExpression(entries) = input.get_inner_expression() else {
            return;
        };
        for entry in entries
            .elements
            .iter()
            .filter_map(ArrayExpressionElement::as_expression)
        {
            match entry.get_inner_expression() {
                Expression::ArrayExpression(pair) => {
                    if let Some(key) = pair
                        .elements
                        .first()
                        .and_then(ArrayExpressionElement::as_expression)
                    {
                        self.string_hint(key);
                    }
                }
                Expression::ObjectExpression(pair) => {
                    for index in ["0", "1"] {
                        self.literal_member(entry.get_inner_expression(), Some(index), false);
                    }
                    for item in &pair.properties {
                        if let ObjectPropertyKind::MethodProperty(method) = item {
                            if method.kind == oxc_ast::ast::ObjectMethodKind::Get
                                && method.key.static_name().is_none_or(|key| key == "0")
                            {
                                self.convert_returns(
                                    method.value.body.as_deref(),
                                    Conversion::StringHint,
                                );
                            }
                        }
                        if let ObjectPropertyKind::ObjectProperty(field) = item {
                            if field.key.static_name().is_none_or(|key| key == "0") {
                                self.string_hint(&field.value);
                            }
                        }
                    }
                }
                other => self.record_target(other),
            }
        }
    }

    // JSON reads the replacement object before recursively serializing its
    // properties. Return expressions are visited before the ordinary AST walk
    // reaches their getters, just like other implicit call targets.
    pub(in crate::test_flow::containers) fn serialized_returns(
        &mut self,
        properties: &[ObjectPropertyKind<'ast>],
    ) -> bool {
        let mut replaced = false;
        for item in properties {
            match item {
                ObjectPropertyKind::MethodProperty(method)
                    if method.key.is_specific_static_name("toJSON") =>
                {
                    if method.kind == oxc_ast::ast::ObjectMethodKind::Method {
                        replaced = true;
                        self.returned_fields(method.value.body.as_deref());
                    }
                }
                ObjectPropertyKind::ObjectProperty(field)
                    if field.key.is_specific_static_name("toJSON") =>
                {
                    replaced |= matches!(
                        field.value.get_inner_expression(),
                        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
                    );
                    match field.value.get_inner_expression() {
                        Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
                            ArrowFunctionBody::FunctionBody(block) => {
                                self.returned_fields(Some(block));
                            }
                            body => {
                                if let Some(value) = body.as_expression() {
                                    self.converted(value, Conversion::Replacement);
                                }
                            }
                        },
                        Expression::FunctionExpression(func) => {
                            self.returned_fields(func.body.as_deref());
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        replaced
    }

    fn returned_fields(&mut self, body: Option<&FunctionBody<'ast>>) {
        self.convert_returns(body, Conversion::Replacement);
    }

    pub(in crate::test_flow::containers) fn convert_returns(
        &mut self,
        body: Option<&FunctionBody<'ast>>,
        kind: Conversion,
    ) {
        if let Some(body) = body {
            Returns(|value: &Expression<'ast>| self.converted(value, kind))
                .visit_function_body(body);
        }
    }

    pub(in crate::test_flow::containers) fn advance_returns(&mut self, body: &FunctionBody<'ast>) {
        Returns(|value: &Expression<'ast>| self.selected_target(value, vec![Some("next")]))
            .visit_function_body(body);
    }

    pub(in crate::test_flow::containers) fn follow_returns(
        &mut self,
        getter: &Function<'ast>,
        path: &[Option<&str>],
        access: super::super::members::Access,
    ) {
        if let Some(body) = &getter.body {
            Returns(|value: &Expression<'ast>| self.descend(value, path, access))
                .visit_function_body(body);
        }
    }
}

// Follow every return in the current body, including branches and try blocks.
// A nested function owns its own returns.
struct Returns<F>(F);

impl<'ast, F: FnMut(&Expression<'ast>)> Visit<'ast> for Returns<F> {
    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'ast>) {
        if let Some(value) = &stmt.argument {
            (self.0)(value);
        }
    }

    fn visit_function(&mut self, _: &Function<'ast>, _: oxc_semantic::ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'ast>) {}
}
