use super::{symbol, AstKind, BindingPattern, Collector, Expression};
use oxc_ast::ast::CallExpression;
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;

impl<'a> Collector<'_, '_, 'a> {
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
