use crate::fx::FxHashSet;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, IdentifierReference, ImportDeclarationSpecifier,
    Program, Statement,
};
use oxc_semantic::{Scoping, SymbolId};

pub(super) struct RemixBindings {
    pub named: FxHashSet<SymbolId>,
    pub namespaces: FxHashSet<SymbolId>,
}

impl RemixBindings {
    pub(super) fn is_empty(&self) -> bool {
        self.named.is_empty() && self.namespaces.is_empty()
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

fn require_source<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    let Expression::CallExpression(call) = expr.get_inner_expression() else {
        return None;
    };
    if !call.callee.is_specific_id("require") {
        return None;
    }
    let Expression::StringLiteral(s) = call
        .arguments
        .first()?
        .as_expression()?
        .get_inner_expression()
    else {
        return None;
    };
    s.value.as_str()
}

pub(super) fn has_remix_import(program: &Program<'_>) -> bool {
    program.body.iter().any(|stmt| match stmt {
        Statement::ImportDeclaration(i) => {
            !i.import_kind.is_type() && i.source.value.as_str() == Some("@remix-run/dev")
        }
        Statement::VariableDeclaration(d) => d.declarations.iter().any(|item| {
            item.init
                .as_ref()
                .and_then(require_source)
                .is_some_and(|s| s == "@remix-run/dev")
        }),
        _ => false,
    })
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
                for spec in import.specifiers.iter().flatten() {
                    match spec {
                        ImportDeclarationSpecifier::ImportSpecifier(s)
                            if !s.import_kind.is_type() && s.imported.name() == "vitePlugin" =>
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
            Statement::VariableDeclaration(decl) => {
                collect_require_bindings(decl, scoping, &mut named, &mut namespaces);
            }
            _ => {}
        }
    }
    RemixBindings { named, namespaces }
}

fn collect_require_bindings(
    decl: &oxc_ast::ast::VariableDeclaration<'_>,
    scoping: &Scoping,
    named: &mut FxHashSet<SymbolId>,
    namespaces: &mut FxHashSet<SymbolId>,
) {
    for item in &decl.declarations {
        let Some(init) = item.init.as_ref() else {
            continue;
        };
        if require_source(init) != Some("@remix-run/dev") {
            continue;
        }
        let Expression::CallExpression(call) = init.get_inner_expression() else {
            continue;
        };
        if let Expression::Identifier(req) = call.callee.get_inner_expression() {
            if resolve_ref(scoping, req).is_some() {
                continue;
            }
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
                        if let BindingPattern::BindingIdentifier(b) = &prop.value {
                            if let Some(id) = b.symbol_id.get() {
                                named.insert(id);
                            }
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
        if import.import_kind.is_type()
            || !matches!(import.source.value.as_str(), Some("vite" | "vitest/config"))
        {
            continue;
        }
        for spec in import.specifiers.iter().flatten() {
            match spec {
                ImportDeclarationSpecifier::ImportSpecifier(s)
                    if !s.import_kind.is_type() && s.imported.name() == "defineConfig" =>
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
