use super::{
    name, AstKind, GetSpan, ImportDeclaration, ImportDeclarationSpecifier, ImportEquals,
    ModuleImport, ModuleImportBinding, Semantic, TSImportType, TSImportTypeQualifier,
    TypeScriptModuleFacts,
};
use oxc_ast::ast::{TSImportEqualsDeclaration, TSModuleReference};
use oxc_syntax::symbol::SymbolId;
pub(super) fn collect(
    value: &ImportDeclaration<'_>,
    semantic: &Semantic<'_>,
    facts: &mut TypeScriptModuleFacts,
) {
    let type_only = value.import_kind.is_type();
    let bindings: Vec<ModuleImportBinding> = value
        .specifiers
        .iter()
        .flatten()
        .map(|specifier| {
            let (local, imported, kind, individual_type) = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(value) => (
                    &value.local,
                    name(&value.imported),
                    "named",
                    value.import_kind.is_type(),
                ),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(value) => {
                    (&value.local, "default".into(), "default", false)
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(value) => {
                    (&value.local, "*".into(), "namespace", false)
                }
            };
            let symbol = local.symbol_id.get().expect("semantic import binding");
            let mut namespace_calls = Vec::new();
            let mut namespace_type_members = Vec::new();
            let namespace_members = if kind != "namespace" {
                None
            } else if type_only {
                namespace_members(semantic, symbol)
            } else {
                super::imports_namespace::import_members(
                    semantic,
                    symbol,
                    &mut namespace_calls,
                    &mut namespace_type_members,
                )
            };
            if kind == "namespace" && !type_only && namespace_members.is_none() {
                if let Some(keys) = super::imports_namespace::spy_members(semantic, symbol) {
                    facts.spy_members.insert(symbol.index(), keys);
                }
            }
            ModuleImportBinding {
                imported,
                local: local.name.to_string(),
                kind: kind.into(),
                type_only: type_only || individual_type,
                binding_id: symbol.index(),
                span: specifier.span().into(),
                namespace_members,
                namespace_calls,
                namespace_type_members,
            }
        })
        .collect();
    facts.imports.push(ModuleImport {
        specifier: crate::ast::js_literal(&value.source).into_owned(),
        type_only: type_only
            || (!bindings.is_empty() && bindings.iter().all(|binding| binding.type_only)),
        span: value.span.into(),
        bindings,
        qualifier: None,
        picked: None,
        is_type_reference: false,
    });
}

/// Records `import("x").Name` written as a type.
pub(super) fn type_reference(
    value: &TSImportType<'_>,
    parent: AstKind<'_>,
    picked: Option<Vec<String>>,
    facts: &mut TypeScriptModuleFacts,
) {
    if value.qualifier.is_some() && matches!(parent, AstKind::TSTypeQuery(_)) {
        facts.import_type_queries.push(value.span.start);
    }
    facts.imports.push(ModuleImport {
        specifier: crate::ast::js_literal(&value.source).into_owned(),
        type_only: true,
        span: value.span.into(),
        bindings: Vec::new(),
        qualifier: qualifier_root(value),
        picked,
        is_type_reference: true,
    });
}

/// Records `import x = require("y")`; `import x = Namespace.Member` loads no module.
pub(super) fn equals(value: &TSImportEqualsDeclaration<'_>, facts: &mut TypeScriptModuleFacts) {
    if let TSModuleReference::ExternalModuleReference(module) = &value.module_reference {
        facts.import_equals.push(ImportEquals {
            specifier: crate::ast::js_literal(&module.expression).into_owned(),
            local: value.id.name.to_string(),
            type_only: value.import_kind.is_type(),
        });
    }
}

/// The root export named by `import("x").Name.Rest`; `None` for a bare module type.
pub(crate) fn qualifier_root(value: &TSImportType<'_>) -> Option<String> {
    let mut name = value.qualifier.as_ref()?;
    loop {
        match name {
            TSImportTypeQualifier::Identifier(identifier) => {
                return Some(identifier.name.to_string())
            }
            TSImportTypeQualifier::QualifiedName(qualified) => name = &qualified.left,
        }
    }
}

/// Members of a type namespace import, or `None` when any reference is not a
/// `ns.Member` left operand (e.g. `typeof ns`) or the namespace is unused.
fn namespace_members(semantic: &Semantic<'_>, symbol: SymbolId) -> Option<Vec<String>> {
    let mut members = Vec::new();
    for reference in semantic.scoping().get_resolved_references(symbol) {
        let node = reference.node_id();
        // An identifier reference can only be the left operand of a qualified name.
        let AstKind::TSQualifiedName(qualified) = semantic.nodes().parent_kind(node) else {
            return None;
        };
        members.push(qualified.right.name.to_string());
    }
    (!members.is_empty()).then_some(members)
}
