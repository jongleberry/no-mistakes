use super::imported_exports::FuncRef;
use super::targets::Target;
use super::Writes;
use oxc_ast::{
    ast::{Argument, ArrayExpressionElement, CallExpression, Expression, ObjectPropertyKind},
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

    pub(super) fn object_values_roots(&self, call: &CallExpression<'_>) -> Vec<Target> {
        call.arguments
            .first()
            .and_then(Argument::as_expression)
            .map(|arg| {
                self.roots(arg)
                    .into_iter()
                    .filter_map(|target| Some(target.step(None)?.wrap_slot(None)))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn object_roots(&self, obj: &oxc_ast::ast::ObjectExpression<'_>) -> Vec<Target> {
        let mut out = Vec::new();
        for prop in &obj.properties {
            match prop {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    out.extend(
                        self.roots(&spread.argument)
                            .into_iter()
                            .map(Target::wrap_shallow),
                    );
                }
                ObjectPropertyKind::ObjectProperty(prop) => {
                    let key = crate::ast::property_key_name(&prop.key).map(|k| k.into_owned());
                    out.extend(
                        self.roots(&prop.value)
                            .into_iter()
                            .map(|t| t.wrap_slot(key.clone())),
                    );
                }
                ObjectPropertyKind::MethodProperty(_) => {}
            }
        }
        out
    }

    pub(super) fn array_roots(&self, arr: &oxc_ast::ast::ArrayExpression<'_>) -> Vec<Target> {
        let mut out = Vec::new();
        for elem in &arr.elements {
            match elem {
                ArrayExpressionElement::Elision(_) => {}
                ArrayExpressionElement::SpreadElement(spread) => {
                    out.extend(
                        self.roots(&spread.argument)
                            .into_iter()
                            .map(Target::wrap_shallow),
                    );
                }
                other => {
                    if let Some(expr) = other.as_expression() {
                        out.extend(self.roots(expr).into_iter().map(|t| t.wrap_slot(None)));
                    }
                }
            }
        }
        out
    }
}

impl Writes<'_, '_> {
    // Callback methods can expose an element or the array itself to arbitrary
    // code. Only accept callbacks whose object parameters stay local reads.
    pub(super) fn safe_callback(&self, call: &CallExpression<'_>) -> bool {
        let Some(callback) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
            return false;
        };
        let (params, span) = match callback.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => (arrow.params.as_ref(), None),
            Expression::FunctionExpression(function) => {
                (function.params.as_ref(), Some(function.span))
            }
            expr => {
                let Some(func) = self.func_ref(expr) else {
                    return false;
                };
                (func.params, Some(func.span))
            }
        };
        if params.rest.is_some() || span.is_some_and(|span| self.uses_unbound_arguments(span)) {
            return false;
        }
        params.items.iter().enumerate().all(|(index, param)| {
            if index == 1
                && call
                    .callee
                    .get_member_expr()
                    .and_then(|m| m.static_property_name())
                    .and_then(|k| k.as_str())
                    != Some("toSorted")
            {
                return true;
            }
            param.pattern.get_binding_identifiers().iter().all(|id| {
                let Some(symbol) = id.symbol_id.get() else {
                    return false;
                };
                let scope = self.semantic.scoping();
                scope.get_resolved_references(symbol).all(|reference| {
                    let nodes = self.semantic.nodes();
                    let parent = nodes.parent_kind(reference.node_id());
                    matches!(parent, AstKind::StaticMemberExpression(member)
                        if matches!(member.property.name.as_str(), "name" | "testDir" | "length"))
                        && !matches!(
                            nodes.ancestor_kinds(reference.node_id()).nth(1),
                            Some(
                                AstKind::AssignmentExpression(_)
                                    | AstKind::ArrayAssignmentTarget(_)
                                    | AstKind::AssignmentTargetRest(_)
                                    | AstKind::AssignmentTargetWithDefault(_)
                                    | AstKind::AssignmentTargetPropertyProperty(_)
                                    | AstKind::ForOfStatement(_)
                                    | AstKind::ForInStatement(_)
                                    | AstKind::UpdateExpression(_)
                                    | AstKind::UnaryExpression(_)
                            )
                        )
                })
            })
        })
    }
}
