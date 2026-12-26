//! Proven module-loader checks for `require` call targets.
use super::is_require_key;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Expression, ImportDeclarationSpecifier, ObjectExpression, ObjectPropertyKind,
};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;

#[derive(Default)]
pub(super) struct ModuleImports {
    factories: Vec<SymbolId>,
    namespaces: Vec<SymbolId>,
}

impl ModuleImports {
    pub(super) fn collect(semantic: &Semantic<'_>) -> Self {
        let (mut imports, scoping) = (Self::default(), semantic.scoping());
        for node in semantic.nodes().iter() {
            let AstKind::ImportDeclaration(import) = node.kind() else {
                continue;
            };
            if import.import_kind.is_type()
                || !matches!(import.source.value.as_str(), Some("node:module" | "module"))
            {
                continue;
            }
            for spec in import.specifiers.iter().flatten() {
                let (sym, is_factory) = match spec {
                    ImportDeclarationSpecifier::ImportSpecifier(n)
                        if !n.import_kind.is_type()
                            && crate::ast::module_export_name(&n.imported).as_ref() == "createRequire" => (n.local.symbol_id.get(), true),
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(d) => (d.local.symbol_id.get(), false),
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => (ns.local.symbol_id.get(), false),
                    _ => continue,
                };
                if let Some(sym) = sym.filter(|&s| !scoping.symbol_is_mutated(s)) {
                    (if is_factory { &mut imports.factories } else { &mut imports.namespaces }).push(sym);
                }
            }
        }
        imports
    }
}

pub(super) fn is_proven_loader_binding(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    imports: &ModuleImports,
) -> bool {
    let (scoping, nodes) = (semantic.scoping(), semantic.nodes());
    if let AstKind::VariableDeclarator(decl) = nodes.kind(scoping.symbol_declaration(symbol)) {
        if matches!(decl.id, BindingPattern::BindingIdentifier(_))
            && decl
                .init
                .as_ref()
                .is_some_and(|init| is_create_require_call(semantic, init, imports))
        {
            return true;
        }
    }
    scoping
        .get_resolved_references(symbol)
        .filter(|r| r.is_write())
        .any(|r| assigned_create_require(semantic, nodes.parent_id(r.node_id()), r.node_id(), imports))
}

pub(super) fn is_proven_loader_member(
    semantic: &Semantic<'_>,
    object: &Expression<'_>,
    imports: &ModuleImports,
) -> bool {
    match unwrap_ts_wrappers(object) {
        Expression::ObjectExpression(obj) => obj_has_create_require(semantic, obj, imports),
        Expression::Identifier(ident) => {
            let scoping = semantic.scoping();
            let Some(symbol) = scoping.get_reference(ident.reference_id()).symbol_id() else {
                return ident.name == "module";
            };
            if imports.namespaces.contains(&symbol) {
                return true;
            }
            if !scoping.symbol_is_mutated(symbol) {
                if let AstKind::VariableDeclarator(decl) = semantic.nodes().kind(scoping.symbol_declaration(symbol)) {
                    let init_is_obj = decl.init.as_ref().is_some_and(|init| {
                        matches!(unwrap_ts_wrappers(init), Expression::ObjectExpression(obj) if obj_has_create_require(semantic, obj, imports))
                    });
                    if matches!(decl.id, BindingPattern::BindingIdentifier(_)) && init_is_obj {
                        return true;
                    }
                }
            }
            has_member_require_create_require(semantic, symbol, imports)
        }
        _ => false,
    }
}

fn is_create_require_call(
    semantic: &Semantic<'_>,
    expr: &Expression<'_>,
    imports: &ModuleImports,
) -> bool {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    if call.optional {
        return false;
    }
    let scoping = semantic.scoping();
    match unwrap_ts_wrappers(&call.callee) {
        Expression::Identifier(id) => scoping
            .get_reference(id.reference_id())
            .symbol_id()
            .is_some_and(|sym| imports.factories.contains(&sym)),
        Expression::StaticMemberExpression(m) if !m.optional && m.property.name == "createRequire" => {
            match unwrap_ts_wrappers(&m.object) {
                Expression::Identifier(id) => scoping
                    .get_reference(id.reference_id())
                    .symbol_id()
                    .is_some_and(|sym| imports.namespaces.contains(&sym)),
                Expression::CallExpression(req) => is_module_require(semantic, req),
                _ => false,
            }
        }
        _ => false,
    }
}

fn is_module_require(semantic: &Semantic<'_>, req: &oxc_ast::ast::CallExpression<'_>) -> bool {
    let scoping = semantic.scoping();
    !req.optional
        && matches!(unwrap_ts_wrappers(&req.callee), Expression::Identifier(id)
            if id.name == "require" && scoping.get_reference(id.reference_id()).symbol_id().is_none())
        && req.arguments.first().and_then(|a| a.as_expression()).is_some_and(|arg| {
            matches!(unwrap_ts_wrappers(arg), Expression::StringLiteral(lit)
                if matches!(lit.value.as_str(), Some("node:module" | "module")))
        })
}

fn obj_has_create_require(
    semantic: &Semantic<'_>,
    obj: &ObjectExpression<'_>,
    imports: &ModuleImports,
) -> bool {
    let mut loader = false;
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::SpreadProperty(_) => loader = false,
            ObjectPropertyKind::ObjectProperty(p) if p.key.is_computed() => loader = false,
            ObjectPropertyKind::ObjectProperty(p) if is_require_key(&p.key) => {
                loader = is_create_require_call(semantic, &p.value, imports);
            }
            ObjectPropertyKind::MethodProperty(m)
                if m.key.is_computed() || is_require_key(&m.key) =>
            {
                loader = false;
            }
            _ => {}
        }
    }
    loader
}

fn assigned_create_require(
    semantic: &Semantic<'_>,
    parent: NodeId,
    target: NodeId,
    imports: &ModuleImports,
) -> bool {
    let nodes = semantic.nodes();
    matches!(nodes.kind(parent), AstKind::AssignmentExpression(a)
        if a.left.span() == nodes.kind(target).span()
            && is_create_require_call(semantic, &a.right, imports))
}

fn has_member_require_create_require(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    imports: &ModuleImports,
) -> bool {
    let nodes = semantic.nodes();
    semantic.scoping().get_resolved_references(symbol).any(|r| {
        let parent = nodes.parent_id(r.node_id());
        matches!(nodes.kind(parent), AstKind::StaticMemberExpression(m) if m.property.name == "require")
            && assigned_create_require(semantic, nodes.parent_id(parent), parent, imports)
    })
}
