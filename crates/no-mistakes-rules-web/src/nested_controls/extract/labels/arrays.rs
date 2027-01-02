use super::{symbol, AstKind, BindingPattern, Collector, Expression, TSType, TSTypeName};
use oxc_ast::ast::CallExpression;
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;

impl<'a> Collector<'_, '_, 'a> {
    pub(super) fn array_element_type<'b>(&self, ty: &'b TSType<'a>) -> Option<&'b TSType<'a>> {
        match ty {
            TSType::TSArrayType(array) => Some(&array.element_type),
            TSType::TSTypeReference(r) => {
                let TSTypeName::IdentifierReference(id) = &r.type_name else {
                    return None;
                };
                let [element] = r.type_arguments.as_ref()?.params.as_slice() else {
                    return None;
                };
                (matches!(id.name.as_str(), "Array" | "ReadonlyArray")
                    && symbol(self.scoping, id).is_none())
                .then_some(element)
            }
            _ => None,
        }
    }

    // The array may be tested for emptiness. A second call, write or escape
    // could change either the elements or the meaning of map.
    fn single_map(&self, sym: SymbolId, receiver: &Expression<'_>) -> bool {
        !self.scoping.symbol_is_mutated(sym)
            && self.scoping.symbol_redeclarations(sym).is_empty()
            && self.scoping.get_resolved_references(sym).all(|r| {
                let AstKind::StaticMemberExpression(member) = self.nodes.parent_kind(r.node_id())
                else {
                    return false;
                };
                member.object.span() == receiver.span()
                    || (member.property.name == "length"
                        && !member.optional
                        && matches!(
                            self.nodes.parent_kind(member.node_id.get()),
                            AstKind::BinaryExpression(_)
                        ))
            })
    }

    pub(in super::super) fn map_label(&mut self, call: &CallExpression<'a>) {
        let Expression::StaticMemberExpression(m) = &call.callee else {
            return;
        };
        if call.optional || m.optional || m.property.name != "map" {
            return;
        }
        let Some(Expression::ArrowFunctionExpression(cb)) =
            call.arguments.first().and_then(|a| a.as_expression())
        else {
            return;
        };
        let [param] = cb.params.items.as_slice() else {
            return;
        };
        let BindingPattern::BindingIdentifier(id) = &param.pattern else {
            return;
        };
        let sym = id.symbol_id();
        if cb.params.rest.is_some()
            || param.initializer.is_some()
            || param.type_annotation.is_some()
            || self.scoping.symbol_is_mutated(sym)
            || !self.scoping.symbol_redeclarations(sym).is_empty()
        {
            return;
        }
        if self.primitive_array(&m.object) {
            self.primitives.insert(sym);
        } else if let Expression::Identifier(array) = &m.object {
            let Some(binding) = symbol(self.scoping, array) else {
                return;
            };
            if let Some(record) = self.labels.arrays.get(&binding) {
                if self.single_map(binding, &m.object) {
                    self.bind_record_label(sym, record.clone());
                }
            }
        }
    }
}
