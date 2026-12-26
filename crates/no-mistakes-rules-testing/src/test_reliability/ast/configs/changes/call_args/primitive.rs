use super::super::super::super::Collector;
use super::super::super::constants::PrimitiveMembers;
use super::super::super::member_path::MemberPath;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use oxc_semantic::SymbolId;
use rustc_hash::FxHashMap;

impl Collector<'_, '_> {
    pub(in super::super::super) fn is_provably_primitive_member(
        &self,
        symbol: SymbolId,
        path: &MemberPath<'_>,
    ) -> bool {
        if !path.has_member() {
            return false;
        }
        self.read_constants.check_primitive_member(
            symbol,
            || self.build_primitive_members(symbol),
            |members| match members {
                PrimitiveMembers::ArrayLength => path.direct_property() == Some("length"),
                PrimitiveMembers::Object(map) if path.depth() == 1 => path
                    .direct_property()
                    .is_some_and(|p| map.get(p).copied().unwrap_or(false)),
                _ => false,
            },
        )
    }

    fn build_primitive_members(&self, symbol: SymbolId) -> PrimitiveMembers {
        if self.bindings.semantic.scoping().symbol_is_mutated(symbol) {
            return PrimitiveMembers::None;
        }
        let Some(init) = self
            .bindings
            .any_var_initializer(symbol)
            .map(unwrap_ts_wrappers)
        else {
            return PrimitiveMembers::None;
        };
        match init {
            Expression::ArrayExpression(_) => PrimitiveMembers::ArrayLength,
            Expression::ObjectExpression(obj) => {
                let mut map = FxHashMap::default();
                for entry in &obj.properties {
                    self.read_constants.record_primitive_prop_visit();
                    let ObjectPropertyKind::ObjectProperty(prop) = entry else {
                        return PrimitiveMembers::None;
                    };
                    let Some(key) = property_key_name(&prop.key) else {
                        return PrimitiveMembers::None;
                    };
                    if key == "__proto__" {
                        return PrimitiveMembers::None;
                    }
                    map.insert(key.into_owned(), self.is_definitely_primitive(&prop.value));
                }
                PrimitiveMembers::Object(map)
            }
            _ => PrimitiveMembers::None,
        }
    }
}
