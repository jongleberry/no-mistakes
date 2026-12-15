use super::super::ast_nav::{lookup, Property};
use super::imported::unwrap_assignment_pattern;
use super::imported_exports::FuncRef;
use super::targets::Wrapper;
use super::Writes;
use oxc_ast::{
    ast::{
        Argument, AssignmentExpression, AssignmentTarget, BindingPattern, CallExpression,
        Expression, ForStatementLeft, IdentifierReference,
    },
    AstKind,
};
use oxc_span::{GetSpan, Span};

impl<'a> Writes<'_, 'a> {
    pub(super) fn func_ref(&self, callee: &Expression<'_>) -> Option<FuncRef<'a>> {
        let Expression::Identifier(id) = callee else {
            return None;
        };
        let symbol = self.symbol(id)?;
        let scope = self.semantic.scoping();
        if scope.symbol_is_mutated(symbol) || !scope.symbol_redeclarations(symbol).is_empty() {
            return None;
        }
        match self.semantic.symbol_declaration(symbol).kind() {
            AstKind::Function(function) => Some(FuncRef::from_func(function)),
            AstKind::VariableDeclarator(decl) => match decl.init.as_ref()?.get_inner_expression() {
                Expression::ArrowFunctionExpression(arrow) => Some(FuncRef::from_arrow(arrow)),
                Expression::FunctionExpression(function) => Some(FuncRef::from_func(function)),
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

    fn bind_assignment_identifier(
        &mut self,
        id: &IdentifierReference<'_>,
        targets: Vec<super::Target>,
        mark_unknown_as_call: bool,
    ) {
        if let Some(alias) = self.symbol(id) {
            let confined_escape = self.confined_span.is_some_and(|confined| {
                let decl_span = self.semantic.symbol_declaration(alias).kind().span();
                !confined.contains_inclusive(decl_span)
            });
            if !confined_escape {
                self.aliases.entry(alias).or_default().extend(targets);
                return;
            }
            for target in targets {
                self.pending
                    .push((target.unwrapped(), super::Mutation::Call));
            }
            return;
        }
        if mark_unknown_as_call {
            for target in targets {
                self.pending
                    .push((target.unwrapped(), super::Mutation::Call));
            }
        }
    }

    pub(super) fn link_assignment(&mut self, assignment: &AssignmentExpression<'_>) {
        let targets = self.roots(&assignment.right);
        if targets.is_empty() {
            return;
        }
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left {
            self.bind_assignment_identifier(id, targets, self.confined_span.is_some());
            return;
        }
        if self.confined_span.is_some() {
            for target in targets {
                self.pending
                    .push((target.unwrapped(), super::Mutation::Call));
            }
        }
    }

    pub(super) fn link_for_of(&mut self, left: &ForStatementLeft<'_>, right: &Expression<'_>) {
        let targets: Vec<_> = self
            .roots(right)
            .into_iter()
            .filter_map(|target| target.step(None))
            .collect();
        if targets.is_empty() {
            return;
        }
        match left {
            ForStatementLeft::VariableDeclaration(declaration) => {
                for target in targets {
                    for declarator in &declaration.declarations {
                        self.bind_pattern(&declarator.id, target.clone());
                    }
                }
            }
            ForStatementLeft::AssignmentTargetIdentifier(id) => {
                self.bind_assignment_identifier(id, targets, true);
            }
            _ => {
                for target in targets {
                    self.pending
                        .push((target.unwrapped(), super::Mutation::Call));
                }
            }
        }
    }

    pub(super) fn link_arguments(&mut self, call: &CallExpression<'_>) {
        let callee = call.callee.get_inner_expression();
        if let Some(func) = self.func_ref(callee) {
            if self.uses_unbound_arguments(func.span) {
                self.unknown_arguments(&call.arguments);
                return;
            }
            for (index, arg) in call.arguments.iter().enumerate() {
                let Some(expr) = arg.as_expression() else {
                    self.unknown_arguments(&call.arguments[index..]);
                    break;
                };
                for argument in self.roots(expr) {
                    // Yield can expose an argument even without a local write. Preserve
                    // parameter links too, since nested writes can reach shared settings.
                    if func.generator && !self.primitive_property(expr, argument.symbol) {
                        self.pending
                            .push((argument.clone().unwrapped(), super::Mutation::Call));
                    }
                    if let Some(param) = func.params.items.get(index) {
                        self.bind_pattern(unwrap_assignment_pattern(&param.pattern), argument);
                    } else {
                        self.pending
                            .push((argument.unwrapped(), super::Mutation::Call));
                    }
                }
            }
            return;
        }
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
            for argument in self.roots(expr) {
                let top_level = argument.path.is_empty() && argument.wrapper == Wrapper::None;
                if !self.readonly_imported_arg(callee, index, top_level) {
                    self.pending
                        .push((argument.unwrapped(), super::Mutation::Call));
                }
            }
        }
    }
}
