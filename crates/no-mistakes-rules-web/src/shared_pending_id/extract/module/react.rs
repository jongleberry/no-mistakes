//! React hook import binding resolution (`useState`, `useTransition`, `useCallback`).

use no_mistakes_core::ast::{js_literal, module_export_name};
use no_mistakes_core::fx::FxHashSet;
use oxc_ast::ast::{Expression, ImportDeclarationSpecifier, Statement};
use oxc_semantic::{Scoping, SymbolId};

pub(in super::super) struct ReactHooks {
    pub(super) use_state: FxHashSet<SymbolId>,
    pub(super) use_transition: FxHashSet<SymbolId>,
    pub(super) use_callback: FxHashSet<SymbolId>,
    pub(super) react_ns: FxHashSet<SymbolId>,
}

impl ReactHooks {
    pub(in super::super) fn is_hook_call(
        &self,
        expr: &Expression<'_>,
        scoping: &Scoping,
        name: &str,
    ) -> bool {
        let targets = match name {
            "useState" => &self.use_state,
            "useTransition" => &self.use_transition,
            "useCallback" => &self.use_callback,
            _ => return false,
        };
        match expr.without_parentheses() {
            Expression::Identifier(id) => scoping
                .get_reference(id.reference_id())
                .symbol_id()
                .is_some_and(|sym| targets.contains(&sym)),
            Expression::StaticMemberExpression(member) if member.property.name == name => {
                match member.object.without_parentheses() {
                    Expression::Identifier(id) => scoping
                        .get_reference(id.reference_id())
                        .symbol_id()
                        .is_some_and(|sym| self.react_ns.contains(&sym)),
                    _ => false,
                }
            }
            _ => false,
        }
    }
}

pub(in super::super) fn collect_react_hooks(statements: &[Statement<'_>]) -> ReactHooks {
    let mut use_state = FxHashSet::default();
    let mut use_transition = FxHashSet::default();
    let mut use_callback = FxHashSet::default();
    let mut react_ns = FxHashSet::default();
    for stmt in statements {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if js_literal(&import.source) != "react" {
            continue;
        }
        for spec in import.specifiers.iter().flatten() {
            match spec {
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    match module_export_name(&named.imported).as_ref() {
                        "useState" => {
                            use_state.insert(named.local.symbol_id());
                        }
                        "useTransition" => {
                            use_transition.insert(named.local.symbol_id());
                        }
                        "useCallback" => {
                            use_callback.insert(named.local.symbol_id());
                        }
                        _ => {}
                    }
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    react_ns.insert(default.local.symbol_id());
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => {
                    react_ns.insert(ns.local.symbol_id());
                }
            }
        }
    }
    ReactHooks {
        use_state,
        use_transition,
        use_callback,
        react_ns,
    }
}
