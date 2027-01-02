use super::{AstKind, BindingPattern, Collector, Component, FormalParameters, Shape, SymbolId};
use oxc_ast::ast::{Expression, TSSignature, TSType, TSTypeName};

#[derive(Clone, Debug)]
pub struct Input {
    pub owner: SymbolId,
    pub excluded: Vec<String>,
    pub callers: Option<Shape>,
}

impl Collector<'_, '_> {
    pub(super) fn record_component(
        &mut self,
        binding: SymbolId,
        component: Component,
        params: &FormalParameters<'_>,
        exported: bool,
    ) {
        if let Some(parameter) = &component.parameter {
            let first = &params.items[0];
            let mut excluded = parameter.omitted.clone();
            if matches!(first.pattern, BindingPattern::ObjectPattern(_)) {
                if let Some(annotation) = &first.type_annotation {
                    self.forbidden(&annotation.type_annotation, &mut excluded);
                }
            }
            let callers = if exported {
                None
            } else {
                self.callers(binding, first.initializer.as_deref())
            };
            self.facts.inputs.insert(
                parameter.binding,
                Input {
                    owner: binding,
                    excluded,
                    callers,
                },
            );
        }
        self.facts.components.insert(binding, component);
    }

    pub(super) fn indirect_access(&self) -> bool {
        let scopes = self.semantic.scoping();
        scopes.root_scope_flags().contains_direct_eval()
            || scopes
                .root_unresolved_references()
                .contains_key("arguments")
    }

    // A reference that escapes, even to a local alias, leaves the caller set open.
    // Closing tags add no arguments. The absence of callers proves nothing.
    fn callers(&self, binding: SymbolId, default: Option<&Expression<'_>>) -> Option<Shape> {
        let scopes = self.semantic.scoping();
        if !scopes.symbol_redeclarations(binding).is_empty()
            || self.indirect_access()
            || !self.semantic.source_type().is_module()
        {
            return None;
        }
        let mut attrs = Vec::new();
        let mut seen = false;
        for reference in scopes.get_resolved_references(binding) {
            match self.semantic.nodes().parent_kind(reference.node_id()) {
                AstKind::JSXOpeningElement(opening) => {
                    seen = true;
                    attrs.extend(self.site(opening).attrs);
                }
                AstKind::JSXClosingElement(_) => {}
                AstKind::CallExpression(call)
                    if !call.optional
                        && matches!(&call.callee, Expression::Identifier(id) if id.node_id() == reference.node_id()) =>
                {
                    let first = match call.arguments.first() {
                        Some(arg) => arg.as_expression()?,
                        None => default?,
                    };
                    let Shape::Object(keys) = self.fixed_object(first) else {
                        return None;
                    };
                    attrs.extend(keys);
                    seen = true;
                }
                _ => return None,
            }
        }
        seen.then_some(Shape::Object(attrs))
    }

    // Structural types allow extra keys, including hyphenated JSX attributes.
    // Only an explicit prohibition gives evidence independent of the callers.
    fn forbidden(&self, ty: &TSType<'_>, excluded: &mut Vec<String>) {
        match ty {
            TSType::TSTypeLiteral(literal) => never_keys(&literal.members, excluded),
            TSType::TSIntersectionType(intersection) => {
                for part in &intersection.types {
                    self.forbidden(part, excluded);
                }
            }
            TSType::TSTypeReference(reference) => {
                let TSTypeName::IdentifierReference(id) = &reference.type_name else {
                    return;
                };
                let Some(symbol) = self.binding(id) else {
                    return;
                };
                match self.semantic.symbol_declaration(symbol).kind() {
                    AstKind::TSTypeAliasDeclaration(alias) => {
                        if let TSType::TSTypeLiteral(literal) = &alias.type_annotation {
                            never_keys(&literal.members, excluded);
                        }
                    }
                    AstKind::TSInterfaceDeclaration(interface) => {
                        never_keys(&interface.body.body, excluded);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn never_keys(members: &[TSSignature<'_>], excluded: &mut Vec<String>) {
    for member in members {
        let TSSignature::TSPropertySignature(property) = member else {
            continue;
        };
        if property.optional
            && property.type_annotation.as_ref().is_some_and(|annotation| {
                matches!(annotation.type_annotation, TSType::TSNeverKeyword(_))
            })
        {
            if let Some(name) = property
                .key
                .static_name()
                .and_then(|key| key.as_str().map(str::to_owned))
            {
                excluded.push(name);
            }
        }
    }
}

/// Count every opening tag, including those with no attributes. Any other
/// runtime use can pass the binding on to callers we cannot inspect.
pub fn direct_jsx_reads(
    scopes: &oxc_semantic::Scoping,
    nodes: &oxc_semantic::AstNodes<'_>,
    binding: SymbolId,
    allow_export: bool,
) -> Option<usize> {
    if scopes.root_scope_flags().contains_direct_eval()
        || !scopes.symbol_redeclarations(binding).is_empty()
        || scopes.symbol_is_mutated(binding)
    {
        return None;
    }
    let mut count = 0;
    for reference in scopes.get_resolved_references(binding) {
        match nodes.parent_kind(reference.node_id()) {
            AstKind::JSXOpeningElement(_) => count += 1,
            AstKind::JSXClosingElement(_) => {}
            AstKind::ExportSpecifier(_) if allow_export => {}
            _ if reference.is_type() => {}
            _ => return None,
        }
    }
    Some(count)
}
