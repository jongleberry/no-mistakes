use super::super::ast_nav::{lookup, Property};
use super::imported::unwrap_assignment_pattern;
use super::targets::Target;
use super::Writes;
use oxc_ast::{
    ast::{
        Argument, AssignmentExpression, AssignmentTarget, BindingPattern, CallExpression,
        Expression, ForStatementLeft, FormalParameters,
    },
    AstKind,
};
use oxc_span::{GetSpan, Span};

impl<'a> Writes<'_, 'a> {
    pub(super) fn parameters(
        &self,
        callee: &Expression<'_>,
    ) -> Option<(&'a FormalParameters<'a>, Span, bool)> {
        let Expression::Identifier(id) = callee else {
            return None;
        };
        let symbol = self.symbol(id)?;
        let scope = self.semantic.scoping();
        if scope.symbol_is_mutated(symbol) || !scope.symbol_redeclarations(symbol).is_empty() {
            return None;
        }
        match self.semantic.symbol_declaration(symbol).kind() {
            AstKind::Function(function) => {
                Some((&function.params, function.span, function.generator))
            }
            AstKind::VariableDeclarator(decl) => match decl.init.as_ref()?.get_inner_expression() {
                Expression::ArrowFunctionExpression(arrow) => {
                    Some((&arrow.params, arrow.span, false))
                }
                Expression::FunctionExpression(function) => {
                    Some((&function.params, function.span, function.generator))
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

    pub(super) fn uses_unbound_arguments(&self, span: Span) -> bool {
        let scoping = self.semantic.scoping();
        let name = oxc_ast::ast::Ident::from("arguments");
        let Some(unresolved) = scoping.root_unresolved_references().get(&name) else {
            return false;
        };
        unresolved.iter().any(|&id| {
            let node_id = scoping.get_reference(id).node_id();
            span.contains_inclusive(self.semantic.nodes().kind(node_id).span())
        })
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

    pub(super) fn link_assignment(&mut self, assignment: &AssignmentExpression<'_>) {
        let Some(target) = self.root(&assignment.right) else {
            return;
        };
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left {
            if let Some(alias) = self.symbol(id) {
                if let Some(confined) = self.confined_span {
                    let decl_span = self.semantic.symbol_declaration(alias).kind().span();
                    if !confined.contains_inclusive(decl_span) {
                        self.pending.push((target, super::Mutation::Call));
                        return;
                    }
                }
                self.aliases.entry(alias).or_default().push(target);
                return;
            }
        }
        if self.confined_span.is_some() {
            self.pending.push((target, super::Mutation::Call));
        }
    }

    pub(super) fn passthrough_call(&self, call: &CallExpression<'_>) -> Option<Target> {
        if call.arguments.len() != 1 {
            return None;
        }
        let arg = call.arguments[0].as_expression()?;
        let inner = self.root(arg)?;
        let callee = call.callee.get_inner_expression();
        (self.config_wrapper(callee)
            || self.parameters(callee).is_some()
            || self.readonly_imported_arg(callee, 0, inner.path.is_empty()))
        .then_some(inner)
    }

    pub(super) fn link_for_of(&mut self, left: &ForStatementLeft<'_>, right: &Expression<'_>) {
        let ForStatementLeft::VariableDeclaration(declaration) = left else {
            return;
        };
        let iter = match right.get_inner_expression() {
            Expression::LogicalExpression(logical) => &logical.left,
            other => other,
        };
        let Some(mut target) = self.root(iter) else {
            return;
        };
        target.path.push(None);
        for declarator in &declaration.declarations {
            self.bind_pattern(&declarator.id, target.clone());
        }
    }

    pub(super) fn link_arguments(&mut self, call: &CallExpression<'_>) {
        let callee = call.callee.get_inner_expression();
        if let Some((params, span, generator)) = self.parameters(callee) {
            if self.uses_unbound_arguments(span) {
                self.unknown_arguments(&call.arguments);
                return;
            }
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
                if let Some(param) = params.items.get(index) {
                    self.bind_pattern(unwrap_assignment_pattern(&param.pattern), argument);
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
            if (matches!(
                key,
                Some("keys" | "values" | "entries" | "hasOwn" | "getOwnPropertyNames")
            ) && matches!(receiver, Expression::Identifier(id) if id.name == "Object" && self.symbol(id).is_none()))
                || (key == Some("isArray")
                    && matches!(receiver, Expression::Identifier(id) if id.name == "Array" && self.symbol(id).is_none()))
            {
                return;
            }
            if !self.array_read(receiver, key, call) {
                self.record(receiver);
            }
        }
        for (index, arg) in call.arguments.iter().enumerate() {
            if let Argument::SpreadElement(spread) = arg {
                self.record(&spread.argument);
                self.unknown_arguments(&call.arguments[index + 1..]);
                break;
            }
            let Some(expr) = arg.as_expression() else {
                continue;
            };
            let Some(argument) = self.root(expr) else {
                continue;
            };
            if !self.readonly_imported_arg(callee, index, argument.path.is_empty()) {
                self.pending.push((argument, super::Mutation::Call));
            }
        }
    }
}
