use super::super::super::Collector;
use super::key::MAX_CONDITION_DEPTH;
use super::relation::{ConditionKey, MemberRoot};
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, IdentifierReference};
use rustc_hash::FxHashMap;

mod process;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn comparable_member(
        &self,
        expr: &'ast Expression<'ast>,
        depth: usize,
    ) -> Option<ConditionKey> {
        self.resolve_member_root(expr, Vec::new(), depth)
    }

    pub(super) fn destructured_member(
        &self,
        ident: &IdentifierReference<'ast>,
    ) -> Option<(&'ast Expression<'ast>, String)> {
        let scope = self.bindings.semantic.scoping();
        let symbol = self.bindings.symbol(ident)?;
        if !scope.symbol_flags(symbol).is_const_variable() || !self.is_immutable_symbol(symbol) {
            return None;
        }
        let decl = self
            .bindings
            .semantic
            .nodes()
            .kind(scope.symbol_declaration(symbol))
            .as_variable_declarator()?;
        if decl.span.end > ident.span.start {
            return None;
        }
        let BindingPattern::ObjectPattern(pattern) = &decl.id else {
            return None;
        };
        let init = decl.init.as_ref()?;
        let prop = self.read_constants.lookup_destructured_member(
            std::ptr::from_ref(decl).addr(),
            symbol,
            || {
                let mut map = FxHashMap::default();
                for prop in &pattern.properties {
                    self.read_constants.record_destructured_prop_visit();
                    if let BindingPattern::BindingIdentifier(bound) = &prop.value {
                        if let (Some(sym), Some(key)) =
                            (bound.symbol_id.get(), property_key_name(&prop.key))
                        {
                            map.insert(sym, key.into_owned());
                        }
                    }
                }
                map
            },
        )?;
        Some((init, prop))
    }

    pub(super) fn resolve_member_root(
        &self,
        expr: &'ast Expression<'ast>,
        mut props: Vec<String>,
        depth: usize,
    ) -> Option<ConditionKey> {
        if depth > MAX_CONDITION_DEPTH {
            return None;
        }
        let mut current = unwrap_ts_wrappers(expr);
        while let Some(member) = current.as_member_expression() {
            let prop = member.static_property_name()?.as_str()?;
            props.push(prop.to_owned());
            current = unwrap_ts_wrappers(member.object());
        }
        match current {
            Expression::ImportMeta(_) => {
                (!props.is_empty() && !self.has_import_meta_write()).then(|| {
                    props.reverse();
                    ConditionKey::Member(MemberRoot::ImportMeta, props)
                })
            }
            Expression::Identifier(ident) => self.resolve_symbol_root(ident, props, depth),
            _ => None,
        }
    }

    fn resolve_symbol_root(
        &self,
        ident: &IdentifierReference<'ast>,
        mut props: Vec<String>,
        depth: usize,
    ) -> Option<ConditionKey> {
        let Some(sym) = self.bindings.symbol(ident) else {
            return (ident.name == "process" && !props.is_empty() && !self.has_process_write())
                .then(|| {
                    props.reverse();
                    ConditionKey::Member(MemberRoot::Process, props)
                });
        };
        if !self.is_immutable_symbol(sym) || self.is_symbol_changed(sym) {
            return None;
        }
        if let Some(init) = self.bindings.constant_initializer(ident) {
            let inner = unwrap_ts_wrappers(init);
            if matches!(inner, Expression::Identifier(_)) || inner.as_member_expression().is_some()
            {
                return self.resolve_member_root(inner, props, depth + 1);
            }
            if let Some(resolved) = self.resolve_member_root(inner, props.clone(), depth + 1) {
                return Some(resolved);
            }
        } else if let Some((init, prop)) = self.destructured_member(ident) {
            props.push(prop);
            return self.resolve_member_root(init, props, depth + 1);
        }
        (!props.is_empty()).then(|| {
            props.reverse();
            ConditionKey::Member(MemberRoot::Symbol(sym), props)
        })
    }
}
