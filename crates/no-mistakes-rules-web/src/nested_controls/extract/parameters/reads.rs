//! The semantic reference list includes later writes and uses inside closures.

use super::{symbol, Collector};
use oxc_ast::{
    ast::{Expression, TSType, TSTypeName},
    AstKind,
};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;

impl<'a> Collector<'_, '_, 'a> {
    pub(in super::super) fn only_field_reads(&self, id: SymbolId) -> bool {
        // A single read cannot hand the object to a writer before rendering.
        self.scoping.get_resolved_reference_ids(id).len() == 1
            || self.scoping.get_resolved_references(id).all(|reference| {
                let AstKind::StaticMemberExpression(member) =
                    self.nodes.parent_kind(reference.node_id())
                else {
                    return false;
                };
                // Accept only value positions. Assignment targets, calls on the
                // receiver, object aliases and computed keys fail closed.
                let mut parent = self.nodes.parent_kind(member.node_id.get());
                if let AstKind::ChainExpression(chain) = parent {
                    parent = self.nodes.parent_kind(chain.node_id.get());
                }
                if let AstKind::CallExpression(call) = parent {
                    return call.callee.span() != member.span;
                }
                matches!(
                    parent,
                    AstKind::JSXExpressionContainer(_)
                        | AstKind::TemplateLiteral(_)
                        | AstKind::ConditionalExpression(_)
                        | AstKind::LogicalExpression(_)
                        | AstKind::VariableDeclarator(_)
                        | AstKind::BinaryExpression(_)
                )
            })
    }

    pub(in super::super) fn array_element<'b>(&self, ty: &'b TSType<'a>) -> Option<&'b TSType<'a>> {
        match ty {
            TSType::TSArrayType(array) => Some(&array.element_type),
            TSType::TSTypeReference(reference) => {
                let TSTypeName::IdentifierReference(name) = &reference.type_name else {
                    return None;
                };
                if !matches!(name.name.as_str(), "Array" | "ReadonlyArray")
                    || symbol(self.scoping, name).is_some()
                {
                    return None;
                }
                let [element] = reference.type_arguments.as_ref()?.params.as_slice() else {
                    return None;
                };
                Some(element)
            }
            _ => None,
        }
    }

    /// A typed array supplies the contextual type inside its callback.
    /// This does not prove that the call itself renders the callback result.
    pub(super) fn bind_callback(&mut self, id: SymbolId, element: &TSType<'a>) {
        let [reference] = self.scoping.get_resolved_reference_ids(id) else {
            return;
        };
        let node = self.scoping.get_reference(*reference).node_id();
        let AstKind::StaticMemberExpression(member) = self.nodes.parent_kind(node) else {
            return;
        };
        let AstKind::CallExpression(call) = self.nodes.parent_kind(member.node_id.get()) else {
            return;
        };
        if !matches!(&call.callee, Expression::StaticMemberExpression(callee) if callee.span==member.span)
            || !self.stable_parameter(id)
            || member.property.name != "map"
            || call.optional
        {
            return;
        }
        let Some(Expression::ArrowFunctionExpression(callback)) =
            call.arguments.first().and_then(|a| a.as_expression())
        else {
            return;
        };
        let [param] = callback.params.items.as_slice() else {
            return;
        };
        if callback.params.rest.is_none()
            && param.initializer.is_none()
            && param.type_annotation.is_none()
        {
            self.bind_parameter(&param.pattern, element);
        }
    }
}
