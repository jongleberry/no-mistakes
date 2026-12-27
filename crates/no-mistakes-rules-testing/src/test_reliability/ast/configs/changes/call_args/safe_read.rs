use super::super::super::super::Collector;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;
use rustc_hash::FxHashMap;

const MAX_ALIAS_DEPTH: usize = 8;

impl Collector<'_, '_> {
    pub(super) fn is_safe_member_read_symbol(&self, sym: SymbolId) -> bool {
        self.read_constants
            .fn_cache
            .cached_safe_member_read_symbol(sym, || self.is_safe_member_read_symbol_at(sym, 0))
    }

    fn is_safe_member_read_symbol_at(&self, sym: SymbolId, depth: usize) -> bool {
        if depth >= MAX_ALIAS_DEPTH {
            return false;
        }
        if self.is_plain_object_symbol(sym) {
            return true;
        }
        let scope = self.bindings.semantic.scoping();
        let decl_kind = self
            .bindings
            .semantic
            .nodes()
            .kind(scope.symbol_declaration(sym));
        match decl_kind {
            AstKind::ImportSpecifier(_)
            | AstKind::ImportDefaultSpecifier(_)
            | AstKind::ImportNamespaceSpecifier(_) => true,
            AstKind::VariableDeclarator(decl) if scope.symbol_flags(sym).is_const_variable() => {
                let Some(init) = decl.init.as_ref() else {
                    return false;
                };
                let init = unwrap_ts_wrappers(init);
                match &decl.id {
                    BindingPattern::BindingIdentifier(_) => {
                        if self.is_env_object_expr(init) {
                            return true;
                        }
                        matches!(
                            init,
                            Expression::Identifier(id)
                                if self.bindings.symbol(id).is_some_and(|target| {
                                    self.is_safe_member_read_symbol_at(target, depth + 1)
                                })
                        )
                    }
                    BindingPattern::ObjectPattern(pat) => {
                        self.is_env_root_expr(init)
                            && self
                                .read_constants
                                .lookup_destructured_member(
                                    std::ptr::from_ref(decl).addr(),
                                    sym,
                                    || {
                                        let mut map = FxHashMap::default();
                                        for prop in &pat.properties {
                                            self.read_constants.record_destructured_prop_visit();
                                            if let BindingPattern::BindingIdentifier(bound) =
                                                &prop.value
                                            {
                                                if let (Some(id), Some(key)) = (
                                                    bound.symbol_id.get(),
                                                    property_key_name(&prop.key),
                                                ) {
                                                    map.insert(id, key.into_owned());
                                                }
                                            }
                                        }
                                        map
                                    },
                                )
                                .as_deref()
                                == Some("env")
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn is_env_root_expr(&self, expr: &Expression<'_>) -> bool {
        match expr {
            Expression::ImportMeta(_) => true,
            Expression::Identifier(id) => {
                id.name == "process" && self.bindings.symbol(id).is_none()
            }
            _ => false,
        }
    }

    fn is_env_object_expr(&self, expr: &Expression<'_>) -> bool {
        expr.as_member_expression().is_some_and(|m| {
            m.static_property_name().and_then(|n| n.as_str()) == Some("env")
                && self.is_env_root_expr(unwrap_ts_wrappers(m.object()))
        })
    }
}
