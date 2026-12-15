use super::super::ast_nav::{lookup, Property};
use super::Writes;
use oxc_ast::{
    ast::{Argument, BindingPattern, CallExpression, Expression, FormalParameters},
    AstKind,
};

impl<'a> Writes<'_, 'a> {
    pub(super) fn parameters(
        &self,
        callee: &Expression<'_>,
    ) -> Option<(&'a FormalParameters<'a>, bool)> {
        let Expression::Identifier(id) = callee else {
            return None;
        };
        let symbol = self.symbol(id)?;
        let scope = self.semantic.scoping();
        if scope.symbol_is_mutated(symbol) || !scope.symbol_redeclarations(symbol).is_empty() {
            return None;
        }
        match self.semantic.symbol_declaration(symbol).kind() {
            AstKind::Function(function) => Some((&function.params, function.generator)),
            AstKind::VariableDeclarator(decl) => match decl.init.as_ref()?.get_inner_expression() {
                Expression::ArrowFunctionExpression(arrow) => Some((&arrow.params, false)),
                Expression::FunctionExpression(function) => {
                    Some((&function.params, function.generator))
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn primitive_property(&self, value: &Expression<'_>, symbol: super::SymbolId) -> bool {
        let Expression::StaticMemberExpression(member) = value.get_inner_expression() else {
            return false;
        };
        let Expression::Identifier(id) = member.object.get_inner_expression() else {
            return false;
        };
        let scope = self.semantic.scoping();
        // A second use can replace the value, including through an alias. Only
        // the argument itself and a direct default export keep this proof local.
        if !scope.symbol_redeclarations(symbol).is_empty()
            || !scope.get_resolved_references(symbol).all(|reference| {
                matches!(
                    self.semantic.nodes().parent_kind(reference.node_id()),
                    AstKind::ExportDefaultDeclaration(_)
                ) || matches!(self.semantic.nodes().kind(reference.node_id()),
                        AstKind::IdentifierReference(other) if other.span == id.span)
            })
        {
            return false;
        }
        let object = match self.semantic.symbol_declaration(symbol).kind() {
            AstKind::VariableDeclarator(decl)
                if matches!(decl.id, BindingPattern::BindingIdentifier(_)) =>
            {
                decl.init.as_ref().map(Expression::get_inner_expression)
            }
            _ => None,
        };
        let Some(Expression::ObjectExpression(object)) = object else {
            return false;
        };
        matches!(
            lookup(object, &Default::default(), member.property.name.as_str()),
            Property::Value(property, _) if matches!(
                property.value.get_inner_expression(),
                Expression::StringLiteral(_) | Expression::BooleanLiteral(_) |
                Expression::NumericLiteral(_) | Expression::NullLiteral(_) | Expression::BigIntLiteral(_)
            )
        )
    }

    pub(super) fn unknown_arguments(&mut self, arguments: &[Argument<'_>]) {
        for arg in arguments {
            if let Argument::SpreadElement(spread) = arg {
                self.record(&spread.argument);
            } else if let Some(expr) = arg.as_expression() {
                self.record(expr);
            }
        }
    }

    pub(super) fn link_arguments(&mut self, call: &CallExpression<'_>) {
        let callee = call.callee.get_inner_expression();
        if let Some((params, generator)) = self.parameters(callee) {
            for (index, arg) in call.arguments.iter().enumerate() {
                let Some(expr) = arg.as_expression() else {
                    self.unknown_arguments(&call.arguments[index..]);
                    break;
                };
                let Some(argument) = self.root(expr) else {
                    continue;
                };
                // Yield can expose an argument even without a local write. Preserve
                // parameter links too, since nested writes can reach shared settings.
                if generator && !self.primitive_property(expr, argument.symbol) {
                    self.pending.push((argument.clone(), super::Mutation::Call));
                }
                let param = params
                    .items
                    .get(index)
                    .and_then(|param| match &param.pattern {
                        BindingPattern::BindingIdentifier(binding) => binding.symbol_id.get(),
                        _ => None,
                    });
                if let Some(parameter) = param {
                    self.aliases.entry(parameter).or_default().push(argument);
                } else {
                    self.pending.push((argument, super::Mutation::Call));
                }
            }
            return;
        }
        // The supported Playwright config wrapper returns its config input.
        if self.config_wrapper(callee) {
            return;
        }
        if let Some(member) = callee.as_member_expression() {
            let receiver = member.object();
            let key = member.static_property_name().and_then(|key| key.as_str());
            if matches!(
                key,
                Some("assign" | "defineProperty" | "defineProperties" | "setPrototypeOf")
            ) && matches!(receiver, Expression::Identifier(id) if id.name == "Object" && self.symbol(id).is_none())
            {
                self.unknown_arguments(&call.arguments[..call.arguments.len().min(1)]);
                return;
            }
            // An unknown method can mutate its receiver just like an array mutator.
            if matches!(key, Some("keys" | "values" | "entries"))
                && matches!(receiver, Expression::Identifier(id) if id.name == "Object" && self.symbol(id).is_none())
            {
                return;
            }
            if !self.array_read(receiver, key, call) {
                self.record(receiver);
            }
        }
        self.unknown_arguments(&call.arguments);
    }
}
