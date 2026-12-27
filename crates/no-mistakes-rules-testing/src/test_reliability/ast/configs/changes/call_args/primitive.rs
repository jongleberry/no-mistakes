use super::super::super::super::Collector;
use super::super::super::constants::PrimitiveMembers;
use super::super::super::member_path::{is_transparent_wrapper, MemberPath};
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use oxc_syntax::operator::UnaryOperator;
use rustc_hash::FxHashMap;

const MAX_PLAIN_DEPTH: usize = 4;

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
                PrimitiveMembers::Object { props, .. } if path.depth() == 1 => path
                    .direct_property()
                    .is_some_and(|p| props.get(p).copied().unwrap_or(false)),
                _ => false,
            },
        )
    }

    pub(in super::super::super) fn is_plain_primitive_symbol(&self, symbol: SymbolId) -> bool {
        self.read_constants.check_primitive_member(
            symbol,
            || self.build_primitive_members(symbol),
            |members| {
                matches!(
                    members,
                    PrimitiveMembers::Object {
                        plain_primitive: true,
                        ..
                    }
                )
            },
        )
    }

    pub(in super::super::super) fn is_plain_primitive_expr(
        &self,
        expr: &Expression<'_>,
        depth: usize,
    ) -> bool {
        if depth > MAX_PLAIN_DEPTH {
            return false;
        }
        if self.is_definitely_primitive(expr) {
            return true;
        }
        match unwrap_ts_wrappers(expr) {
            Expression::ObjectExpression(obj) => obj.properties.iter().all(|entry| {
                let ObjectPropertyKind::ObjectProperty(prop) = entry else {
                    return false;
                };
                property_key_name(&prop.key).is_some_and(|k| k != "__proto__")
                    && self.is_plain_primitive_expr(&prop.value, depth + 1)
            }),
            Expression::ArrayExpression(arr) => arr.elements.iter().all(|el| {
                el.as_expression()
                    .is_some_and(|e| self.is_plain_primitive_expr(e, depth + 1))
            }),
            _ => false,
        }
    }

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
        self.bindings
            .any_var_initializer(symbol)
            .is_some_and(|init| self.is_array_receiver_expr(init, path))
    }

    pub(in super::super::super) fn is_unmutated_array_symbol(&self, symbol: SymbolId) -> bool {
        self.read_constants.check_primitive_member(
            symbol,
            || self.build_primitive_members(symbol),
            |members| matches!(members, PrimitiveMembers::ArrayLength),
        )
    }

    fn has_any_property_write(&self, symbol: SymbolId) -> bool {
        let scope = self.bindings.semantic.scoping();
        let nodes = self.bindings.semantic.nodes();
        scope.get_resolved_references(symbol).any(|reference| {
            let mut span = nodes.kind(reference.node_id()).span();
            let mut path = MemberPath::new();
            for parent in nodes.ancestor_kinds(reference.node_id()) {
                if is_transparent_wrapper(parent) || path.step(parent, span) {
                    span = parent.span();
                    continue;
                }
                return match parent {
                    AstKind::AssignmentExpression(set) => {
                        path.has_member() && set.left.span() == span
                    }
                    AstKind::UpdateExpression(_) => path.has_member(),
                    AstKind::UnaryExpression(u) => u.operator == UnaryOperator::Delete,
                    AstKind::CallExpression(call) if call.callee.span() == span => {
                        path.has_member()
                    }
                    AstKind::CallExpression(call) => self.mutates_first_arg(call, span),
                    _ => false,
                };
            }
            false
        })
    }

    fn build_primitive_members(&self, symbol: SymbolId) -> PrimitiveMembers {
        if self.bindings.semantic.scoping().symbol_is_mutated(symbol)
            || self.has_any_property_write(symbol)
        {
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
                let mut entries = FxHashMap::default();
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
                    let is_prim = self.is_definitely_primitive(&prop.value);
                    let is_plain = is_prim || self.is_plain_primitive_expr(&prop.value, 1);
                    entries.insert(key.into_owned(), (is_prim, is_plain));
                }
                let plain_primitive = entries.values().all(|&(_, tree)| tree);
                let props = entries.into_iter().map(|(k, (p, _))| (k, p)).collect();
                PrimitiveMembers::Object {
                    props,
                    plain_primitive,
                }
            }
            _ => PrimitiveMembers::None,
        }
    }
}
