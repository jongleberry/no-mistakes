use super::super::super::super::Collector;
use super::super::super::constants::NestedArrays;
use super::super::super::member_path::MemberPath;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use oxc_semantic::SymbolId;
use rustc_hash::FxHashMap;

impl Collector<'_, '_> {
    pub(in super::super::super) fn is_array_receiver_expr(
        &self,
        root: &Expression<'_>,
        path: &MemberPath<'_>,
    ) -> bool {
        let root = unwrap_ts_wrappers(root);
        if path.depth() == 1 {
            return matches!(root, Expression::ArrayExpression(_));
        }
        let (2, Some(target), Expression::ObjectExpression(obj)) =
            (path.depth(), path.first_property(), root)
        else {
            return false;
        };
        let mut found = None;
        for entry in &obj.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = entry else {
                return false;
            };
            let Some(key) = property_key_name(&prop.key).filter(|k| k != "__proto__") else {
                return false;
            };
            if key == target {
                found = Some(prop);
            }
        }
        found
            .is_some_and(|p| matches!(unwrap_ts_wrappers(&p.value), Expression::ArrayExpression(_)))
    }

    pub(in super::super::super) fn is_array_receiver_symbol(
        &self,
        symbol: SymbolId,
        path: &MemberPath<'_>,
    ) -> bool {
        self.read_constants.check_nested_array(
            symbol,
            || self.build_nested_arrays(symbol),
            |arrays| match arrays {
                NestedArrays::RootArray => path.depth() == 1,
                NestedArrays::Object(set) => {
                    path.depth() == 2 && path.first_property().is_some_and(|p| set.contains(p))
                }
                NestedArrays::None => false,
            },
        )
    }

    fn build_nested_arrays(&self, symbol: SymbolId) -> NestedArrays {
        let Some(init) = self
            .bindings
            .any_var_initializer(symbol)
            .map(unwrap_ts_wrappers)
        else {
            return NestedArrays::None;
        };
        match init {
            Expression::ArrayExpression(_) => NestedArrays::RootArray,
            Expression::ObjectExpression(obj) => {
                let mut map = FxHashMap::default();
                for entry in &obj.properties {
                    self.read_constants.record_array_prop_visit();
                    let ObjectPropertyKind::ObjectProperty(prop) = entry else {
                        return NestedArrays::None;
                    };
                    let Some(key) = property_key_name(&prop.key).filter(|k| k != "__proto__")
                    else {
                        return NestedArrays::None;
                    };
                    let is_arr = matches!(
                        unwrap_ts_wrappers(&prop.value),
                        Expression::ArrayExpression(_)
                    );
                    map.insert(key.into_owned(), is_arr);
                }
                let keys = map
                    .into_iter()
                    .filter_map(|(k, ok)| ok.then_some(k))
                    .collect();
                NestedArrays::Object(keys)
            }
            _ => NestedArrays::None,
        }
    }
}
