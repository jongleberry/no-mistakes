use super::super::super::super::Collector;
use super::super::super::member_path::MemberPath;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use oxc_semantic::SymbolId;

impl Collector<'_, '_> {
    pub(in super::super::super) fn is_provably_primitive_member(
        &self,
        symbol: SymbolId,
        path: &MemberPath<'_>,
    ) -> bool {
        if !path.has_member() || self.bindings.semantic.scoping().symbol_is_mutated(symbol) {
            return false;
        }
        let Some(init) = self
            .bindings
            .any_var_initializer(symbol)
            .map(unwrap_ts_wrappers)
        else {
            return false;
        };
        match init {
            Expression::ArrayExpression(_) => path.direct_property() == Some("length"),
            Expression::ObjectExpression(obj) if path.depth() == 1 => {
                let Some(prop_name) = path.direct_property() else {
                    return false;
                };
                let mut value = None;
                for entry in &obj.properties {
                    let ObjectPropertyKind::ObjectProperty(prop) = entry else {
                        return false;
                    };
                    let Some(key) = property_key_name(&prop.key) else {
                        return false;
                    };
                    if key == prop_name {
                        value = Some(&prop.value);
                    }
                }
                value.is_some_and(|e| self.is_definitely_primitive(e))
            }
            _ => false,
        }
    }
}
