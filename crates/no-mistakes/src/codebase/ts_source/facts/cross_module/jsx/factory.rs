use super::{
    render::final_return, AstKind, Attribute, BindingPattern, Collector, Expression, Shape,
};
use oxc_ast::ast::{
    ArrowFunctionBody, CallExpression, FormalParameters, ObjectPropertyKind, Statement,
};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::LogicalOperator;

impl Collector<'_, '_> {
    pub(super) fn jsx_spread(&self, expression: &Expression<'_>) -> Shape {
        match expression.get_inner_expression() {
            Expression::CallExpression(call) => self.factory(call).unwrap_or(Shape::Unknown),
            Expression::ConditionalExpression(branch) => Shape::Alternatives(Box::new([
                self.branch(&branch.consequent),
                self.branch(&branch.alternate),
            ])),
            // A falsy primitive contributes no enumerable keys.
            Expression::LogicalExpression(expr) if expr.operator == LogicalOperator::And => {
                Shape::Alternatives(Box::new([
                    Shape::Object(Vec::new()),
                    self.branch(&expr.right),
                ]))
            }
            _ => self.shape(expression),
        }
    }

    fn branch(&self, expr: &Expression<'_>) -> Shape {
        match expr.get_inner_expression() {
            Expression::CallExpression(call) => self.factory(call).unwrap_or(Shape::Unknown),
            // Null and boolean branches contribute no own enumerable keys.
            Expression::NullLiteral(_) | Expression::BooleanLiteral(_) => Shape::Object(Vec::new()),
            _ => self.fixed_object(expr),
        }
    }

    // Only direct calls. Never expand another call in a return value or argument.
    fn factory(&self, call: &CallExpression<'_>) -> Option<Shape> {
        let Expression::Identifier(id) = call.callee.get_inner_expression() else {
            return None;
        };
        let symbol = self.binding(id)?;
        let scopes = self.semantic.scoping();
        if call.optional
            || scopes.symbol_is_mutated(symbol)
            || !scopes.symbol_redeclarations(symbol).is_empty()
        {
            return None;
        }
        if scopes.symbol_flags(symbol).is_import() {
            return Some(Shape::ImportedCall(symbol));
        }
        let node = self.semantic.symbol_declaration(symbol);
        let function = match node.kind() {
            AstKind::Function(f) if f.is_function_declaration() && !f.r#async && !f.generator => f,
            AstKind::VariableDeclarator(var)
                if matches!(self.semantic.nodes().parent_kind(node.id()),
                AstKind::VariableDeclaration(decl) if decl.kind.is_const()) =>
            {
                var.id.get_binding_identifier()?;
                let Expression::ArrowFunctionExpression(arrow) =
                    var.init.as_ref()?.get_inner_expression()
                else {
                    return None;
                };
                if arrow.r#async {
                    return None;
                }
                let result = match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => final_return(body)?,
                    _ => arrow.get_expression()?,
                };
                return Some(self.fixed_object(result));
            }
            _ => return None,
        };
        let body = function.body.as_ref()?;
        let (Statement::ReturnStatement(ret), setup) = body.statements.split_last()? else {
            return None;
        };
        let result = ret.argument.as_ref()?.get_inner_expression();
        // A fresh literal with fixed keys cannot be changed by earlier setup
        // or by the values assigned to its properties. Never follow a stored object.
        if setup.iter().all(
            |stmt| matches!(stmt, Statement::VariableDeclaration(decl) if decl.kind.is_const()),
        ) {
            let fixed = self.fixed_object(result);
            if !matches!(fixed, Shape::Unknown) {
                return Some(fixed);
            }
        }
        if !setup.is_empty() || function.params.rest.is_some() {
            return None;
        }
        self.with_overrides(call, &function.params, result)
    }

    fn with_overrides(
        &self,
        call: &CallExpression<'_>,
        params: &FormalParameters<'_>,
        result: &Expression<'_>,
    ) -> Option<Shape> {
        let [param] = params.items.as_slice() else {
            return None;
        };
        let mut keys = Vec::new();
        let BindingPattern::BindingIdentifier(binding) = &param.pattern else {
            return None;
        };
        let symbol = binding.symbol_id.get()?;
        let scopes = self.semantic.scoping();
        if scopes.get_resolved_references(symbol).take(2).count() != 1 {
            return None;
        }
        // Even without a named read, arguments[0] or eval can change the object.
        let mut indirect = IndirectAccess(false);
        indirect.visit_expression(result);
        if indirect.0 {
            return None;
        }
        let input = match call.arguments.as_slice() {
            [] => param.initializer.as_deref()?,
            [argument] => argument.as_expression()?,
            _ => return None,
        };
        self.collect_keys(input.get_inner_expression(), None, &mut keys)?;
        self.collect_keys(result, Some(symbol), &mut keys)?;
        Some(Shape::Object(keys))
    }
}

struct IndirectAccess(bool);

impl<'a> Visit<'a> for IndirectAccess {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.0 |= matches!(id.name.as_str(), "arguments" | "eval");
    }
}

impl Collector<'_, '_> {
    pub(super) fn fixed_object(&self, expression: &Expression<'_>) -> Shape {
        let mut keys = Vec::new();
        match self.collect_keys(expression.get_inner_expression(), None, &mut keys) {
            Some(()) => Shape::Object(keys),
            None => Shape::Unknown,
        }
    }

    fn collect_keys(
        &self,
        expression: &Expression<'_>,
        mut parameter: Option<oxc_semantic::SymbolId>,
        keys: &mut Vec<Attribute>,
    ) -> Option<()> {
        let Expression::ObjectExpression(object) = expression else {
            return None;
        };
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(prop) => {
                    let name = prop.key.static_name()?;
                    let key = name.as_str()?;
                    if key == "__proto__" {
                        return None;
                    }
                    keys.push(Attribute::Key(key.to_owned()));
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    let Expression::Identifier(id) = spread.argument.get_inner_expression() else {
                        return None;
                    };
                    if self.binding(id)? != parameter.take()? {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        parameter.is_none().then_some(())
    }
}
