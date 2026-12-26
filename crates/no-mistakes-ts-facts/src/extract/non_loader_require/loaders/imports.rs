//! `node:module` / `module` import and `createRequire(...)` call recognition.
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ImportDeclarationSpecifier};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;

#[derive(Default)]
pub(in super::super) struct ModuleImports {
    pub(super) factories: Vec<SymbolId>,
    pub(super) namespaces: Vec<SymbolId>,
}

impl ModuleImports {
    pub(in super::super) fn collect(semantic: &Semantic<'_>) -> Self {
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
                            && crate::ast::module_export_name(&n.imported).as_ref()
                                == "createRequire" =>
                    {
                        (n.local.symbol_id.get(), true)
                    }
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(d) => {
                        (d.local.symbol_id.get(), false)
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(ns) => {
                        (ns.local.symbol_id.get(), false)
                    }
                    _ => continue,
                };
                if let Some(sym) = sym.filter(|&s| !scoping.symbol_is_mutated(s)) {
                    if is_factory {
                        imports.factories.push(sym);
                    } else if is_non_escaping_create_require_namespace(semantic, sym) {
                        imports.namespaces.push(sym);
                    }
                }
            }
        }
        imports
    }
}

pub(super) fn is_create_require_call(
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
        Expression::StaticMemberExpression(m)
            if !m.optional && m.property.name == "createRequire" =>
        {
            match unwrap_ts_wrappers(&m.object) {
                Expression::Identifier(id) => scoping
                    .get_reference(id.reference_id())
                    .symbol_id()
                    .is_some_and(|sym| imports.namespaces.contains(&sym)),
                _ => false,
            }
        }
        _ => false,
    }
}

fn is_direct_method_call(semantic: &Semantic<'_>, node_id: NodeId, method_name: &str) -> bool {
    let nodes = semantic.nodes();
    let parent = nodes.parent_id(node_id);
    let AstKind::StaticMemberExpression(m) = nodes.kind(parent) else {
        return false;
    };
    if m.optional || m.property.name != method_name {
        return false;
    }
    let grand = nodes.parent_id(parent);
    matches!(
        nodes.kind(grand),
        AstKind::CallExpression(call) if !call.optional && call.callee.span() == m.span
    )
}

fn is_non_escaping_create_require_namespace(semantic: &Semantic<'_>, symbol: SymbolId) -> bool {
    semantic
        .scoping()
        .get_resolved_references(symbol)
        .all(|r| is_direct_method_call(semantic, r.node_id(), "createRequire"))
}

pub(super) fn has_free_module_require_write(semantic: &Semantic<'_>) -> bool {
    let scoping = semantic.scoping();
    let Some(refs) = scoping
        .root_unresolved_references()
        .get(&oxc_str::Ident::from("module"))
    else {
        return false;
    };
    refs.iter()
        .any(|&ref_id| !is_direct_method_call(semantic, scoping.get_reference(ref_id).node_id(), "require"))
}
