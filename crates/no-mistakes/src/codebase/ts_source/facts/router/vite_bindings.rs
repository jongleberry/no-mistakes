use super::vite_require::{
    has_unshadowed_remix_require, is_remix_require_plugin, is_unshadowed_remix_require,
};
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Declaration, Expression, IdentifierReference,
    ImportDeclaration, ImportDeclarationSpecifier, Program, Statement, VariableDeclaration,
};
use oxc_semantic::{Scoping, SymbolId};

pub(super) struct RemixBindings {
    pub named: FxHashSet<SymbolId>,
    pub namespaces: FxHashSet<SymbolId>,
    pub has_require: bool,
}

impl RemixBindings {
    pub(super) fn is_empty(&self) -> bool {
        self.named.is_empty() && self.namespaces.is_empty() && !self.has_require
    }
}

pub(super) struct DefineConfigBindings {
    named: FxHashSet<SymbolId>,
    namespaces: FxHashSet<SymbolId>,
}

pub(super) fn resolve_ref(scoping: &Scoping, id: &IdentifierReference<'_>) -> Option<SymbolId> {
    scoping.get_reference(id.reference_id.get()?).symbol_id()
}

pub(super) fn is_mutated(scoping: &Scoping, sym: SymbolId) -> bool {
    scoping.get_resolved_references(sym).any(|r| r.is_write())
}

fn unwrap_binding_id(pat: &BindingPattern<'_>) -> Option<SymbolId> {
    match pat {
        BindingPattern::BindingIdentifier(b) => b.symbol_id.get(),
        BindingPattern::AssignmentPattern(a) => unwrap_binding_id(&a.left),
        _ => None,
    }
}

pub(super) fn collect_bindings(program: &Program<'_>, scoping: &Scoping) -> RemixBindings {
    let mut named = FxHashSet::default();
    let mut namespaces = FxHashSet::default();
    for stmt in &program.body {
        match stmt {
            Statement::ImportDeclaration(import)
                if !import.import_kind.is_type()
                    && import.source.value.as_str() == Some("@remix-run/dev") =>
            {
                collect_import_specifiers(import, "vitePlugin", &mut named, &mut namespaces);
            }
            Statement::VariableDeclaration(decl) => {
                collect_require_bindings(decl, scoping, &mut named, &mut namespaces);
            }
            Statement::ExportDeclaration(e) => {
                if let Declaration::VariableDeclaration(decl) = &e.declaration {
                    collect_require_bindings(decl, scoping, &mut named, &mut namespaces);
                }
            }
            _ => {}
        }
    }
    RemixBindings {
        named,
        namespaces,
        has_require: has_unshadowed_remix_require(program, scoping),
    }
}

fn collect_import_specifiers(
    import: &ImportDeclaration<'_>,
    export_name: &str,
    named: &mut FxHashSet<SymbolId>,
    namespaces: &mut FxHashSet<SymbolId>,
) {
    for spec in import.specifiers.iter().flatten() {
        match spec {
            ImportDeclarationSpecifier::ImportSpecifier(s)
                if !s.import_kind.is_type() && s.imported.name() == export_name =>
            {
                if let Some(id) = s.local.symbol_id.get() {
                    named.insert(id);
                }
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                if let Some(id) = s.local.symbol_id.get() {
                    namespaces.insert(id);
                }
            }
            _ => {}
        }
    }
}

fn collect_require_bindings(
    decl: &VariableDeclaration<'_>,
    scoping: &Scoping,
    named: &mut FxHashSet<SymbolId>,
    namespaces: &mut FxHashSet<SymbolId>,
) {
    for item in &decl.declarations {
        let Some(init) = item.init.as_ref() else {
            continue;
        };
        if is_remix_require_plugin(init, scoping) {
            if let Some(id) = unwrap_binding_id(&item.id) {
                named.insert(id);
            }
            continue;
        }
        if !is_unshadowed_remix_require(init, scoping) {
            continue;
        }
        match &item.id {
            BindingPattern::BindingIdentifier(b) => {
                if let Some(id) = b.symbol_id.get() {
                    namespaces.insert(id);
                }
            }
            BindingPattern::ObjectPattern(obj) => {
                for prop in &obj.properties {
                    if prop.key.is_specific_static_name("vitePlugin") {
                        if let Some(id) = unwrap_binding_id(&prop.value) {
                            named.insert(id);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

pub(super) fn collect_define_config(program: &Program<'_>) -> DefineConfigBindings {
    let mut named = FxHashSet::default();
    let mut namespaces = FxHashSet::default();
    for stmt in &program.body {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if !import.import_kind.is_type()
            && matches!(import.source.value.as_str(), Some("vite" | "vitest/config"))
        {
            collect_import_specifiers(import, "defineConfig", &mut named, &mut namespaces);
        }
    }
    DefineConfigBindings { named, namespaces }
}

pub(super) fn is_define_config_call(
    call: &CallExpression<'_>,
    scoping: &Scoping,
    cfg: &DefineConfigBindings,
) -> bool {
    match call.callee.get_inner_expression() {
        Expression::Identifier(id) => match resolve_ref(scoping, id) {
            Some(sym) => cfg.named.contains(&sym),
            None => id.name == "defineConfig",
        },
        Expression::StaticMemberExpression(m) if m.property.name == "defineConfig" => {
            let Expression::Identifier(id) = m.object.get_inner_expression() else {
                return false;
            };
            resolve_ref(scoping, id).is_some_and(|sym| cfg.namespaces.contains(&sym))
        }
        _ => false,
    }
}
