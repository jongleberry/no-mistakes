use super::{Lowerer, ScopeId};
use crate::navigation::ir::{Expr, ExprId, FunctionId, UNKNOWN};
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, FormalParameters, Function,
    ObjectPattern, TSTypeAnnotation,
};
use oxc_ast_visit::Visit;

impl<'a> Lowerer<'_> {
    /// Lower a function expression or declaration. An overload signature or an
    /// ambient declaration has no body and no value.
    pub(super) fn function(&mut self, function: &Function<'a>) -> Option<ExprId> {
        let body = function.body.as_ref()?;
        let id = self.function_with(&function.params, true, |lowerer| {
            if let Some(name) = &function.id {
                let itself = lowerer.push(Expr::Function(lowerer.context.function));
                lowerer.declare(lowerer.context.scope, name.name.as_str(), Some(itself));
            }
            lowerer.function_body(body);
        });
        Some(self.push(Expr::Function(id)))
    }

    pub(super) fn arrow(&mut self, arrow: &ArrowFunctionExpression<'a>) -> ExprId {
        let id = self.function_with(&arrow.params, false, |lowerer| match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => lowerer.function_body(body),
            body => {
                let value = lowerer.expression(body.to_expression());
                let function = lowerer.context.function;
                lowerer.file.returns.push((function, value));
            }
        });
        self.push(Expr::Function(id))
    }

    fn function_body(&mut self, body: &oxc_ast::ast::FunctionBody<'a>) {
        use oxc_ast::ast::Statement;
        let start = self.file.returns.len();
        self.visit_statements(&body.statements);
        let function = self.context.function;
        // A conditional return may leave the caller's default argument in play.
        if self.file.returns[start..]
            .iter()
            .any(|(id, _)| *id == function)
            && !body.statements.iter().any(|s| {
                matches!(
                    s,
                    Statement::ReturnStatement(_) | Statement::ThrowStatement(_)
                )
            })
        {
            let value = self.push(Expr::Undefined);
            self.file.returns.push((function, value));
        }
    }

    fn function_with(
        &mut self,
        parameters: &FormalParameters<'a>,
        binds_this: bool,
        body: impl FnOnce(&mut Self),
    ) -> FunctionId {
        self.in_function(binds_this, |lowerer| {
            let function = lowerer.context.function;
            let scope = lowerer.context.scope;
            for (index, parameter) in parameters.items.iter().enumerate() {
                let mut value = lowerer.push(Expr::Parameter(function, index as u32));
                if let Some(default) = &parameter.initializer {
                    let default = lowerer.expression(default);
                    value = lowerer.push(Expr::Default(value, default));
                }
                if parameter.accessibility.is_some() || parameter.readonly {
                    lowerer.parameter_property(&parameter.pattern, value);
                }
                lowerer.pattern(scope, &parameter.pattern, Some(value));
                lowerer.declared_type(
                    scope,
                    &parameter.pattern,
                    parameter.type_annotation.as_deref(),
                );
            }
            let rest = parameters.rest.as_ref().map(|parameter| {
                let rest = lowerer.push(Expr::Rest);
                lowerer.pattern(scope, &parameter.rest.argument, Some(rest));
                rest
            });
            lowerer.file.functions[function as usize] = (parameters.items.len() as u32, rest);
            body(lowerer);
        })
    }

    /// Lower code that runs as its own function.
    pub(super) fn in_function(
        &mut self,
        binds_this: bool,
        body: impl FnOnce(&mut Self),
    ) -> FunctionId {
        let function = self.file.functions.len() as FunctionId;
        self.file.functions.push((0, None));
        self.in_scope(|lowerer| {
            lowerer.context.var_scope = lowerer.context.scope;
            lowerer.context.function = function;
            if binds_this {
                lowerer.context.this = function;
            }
            body(lowerer);
        });
        function
    }

    /// `constructor(readonly page: Page)` also writes `this.page`.
    fn parameter_property(&mut self, pattern: &BindingPattern<'a>, value: ExprId) {
        let name = match pattern {
            BindingPattern::AssignmentPattern(default) => &default.left,
            pattern => pattern,
        };
        if let BindingPattern::BindingIdentifier(name) = name {
            let this = self.push(Expr::This(self.context.this));
            let name = self.text(name.name.as_str());
            self.effect(Expr::Assign(this, name, value));
        }
    }

    pub(super) fn declared_type(
        &mut self,
        scope: ScopeId,
        pattern: &BindingPattern<'a>,
        annotation: Option<&TSTypeAnnotation<'a>>,
    ) {
        let (BindingPattern::BindingIdentifier(name), Some(annotation)) = (pattern, annotation)
        else {
            return;
        };
        if let Some(target) = self.type_name(&annotation.type_annotation) {
            let name = self.text(name.name.as_str());
            let variable = self.bindings[&(scope, name)];
            self.file.variable_types.push((variable, target));
        }
    }

    pub(super) fn pattern(
        &mut self,
        scope: ScopeId,
        pattern: &BindingPattern<'a>,
        value: Option<ExprId>,
    ) {
        match pattern {
            BindingPattern::BindingIdentifier(name) => {
                self.declare(scope, name.name.as_str(), value);
            }
            BindingPattern::AssignmentPattern(default) => {
                let fallback = self.expression(&default.right);
                let value = value.map(|value| self.push(Expr::Default(value, fallback)));
                self.pattern(scope, &default.left, value);
            }
            BindingPattern::ObjectPattern(object) => {
                self.object_pattern(scope, object, value.unwrap_or(UNKNOWN));
            }
            BindingPattern::ArrayPattern(array) => {
                let source = value.unwrap_or(UNKNOWN);
                for (index, element) in array.elements.iter().enumerate() {
                    if let Some(element) = element.as_binding_pattern() {
                        let index = self.literal(&index.to_string());
                        let item = self.push(Expr::Index(source, index));
                        self.pattern(scope, element, Some(item));
                    }
                }
                if let Some(rest) = &array.rest {
                    // The positions shift, so any item can be at each of them.
                    let items = self.push(Expr::Spread(source));
                    let items = self.file.push_list([items]);
                    let items = self.push(Expr::Array(items));
                    self.pattern(scope, &rest.argument, Some(items));
                }
            }
        }
    }

    fn object_pattern(&mut self, scope: ScopeId, object: &ObjectPattern<'a>, source: ExprId) {
        for property in &object.properties {
            let item = match static_property_key_name(&property.key) {
                Some(name) => Expr::Member(source, self.text(&name)),
                None => {
                    let key = property.key.as_expression();
                    let key = key.map_or(UNKNOWN, |key| self.expression(key));
                    Expr::Index(source, key)
                }
            };
            // Playwright sets up every fixture a callback names, used or not.
            let item = self.effect(item);
            self.pattern(scope, &property.value, Some(item));
        }
        if let Some(rest) = &object.rest {
            // Only the names above are missing, and no code reads those from it.
            self.pattern(scope, &rest.argument, Some(source));
        }
    }
}
