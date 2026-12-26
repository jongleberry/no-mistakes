//! `node:module` / `module` import and `createRequire(...)` call recognition.
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ImportDeclarationSpecifier};
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SymbolId};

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
                    } else {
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
        && matches!(
            unwrap_ts_wrappers(&req.callee),
            Expression::Identifier(id)
                if id.name == "require"
                    && scoping.get_reference(id.reference_id()).symbol_id().is_none()
        )
        && req
            .arguments
            .first()
            .and_then(|a| a.as_expression())
            .is_some_and(|arg| {
                matches!(
                    unwrap_ts_wrappers(arg),
                    Expression::StringLiteral(lit)
                        if matches!(lit.value.as_str(), Some("node:module" | "module"))
                )
            })
}
