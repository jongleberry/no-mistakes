//! Oxc gives a type import and a same-named function one symbol. Keep its
//! index for runtime lookups and append the type after all semantic IDs.
use super::{ModuleBinding, TypeScriptModuleFacts};
use crate::fx::FxHashMap;
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_syntax::symbol::SymbolId;

pub(super) fn origins(
    semantic: &Semantic<'_>,
    id: SymbolId,
) -> Option<(oxc_span::Span, oxc_span::Span)> {
    let [a, b] = semantic.scoping().symbol_redeclarations(id) else {
        return None;
    };
    let (import, value) = if a.flags.is_type_import() {
        (a, b)
    } else {
        (b, a)
    };
    if !import.flags.is_type_import()
        || !matches!(
            semantic.nodes().kind(import.declaration),
            AstKind::ImportSpecifier(_)
        )
    {
        return None;
    }
    let AstKind::Function(function) = semantic.nodes().kind(value.declaration) else {
        return None;
    };
    function.body.as_ref().map(|_| (import.span, value.span))
}

pub(super) fn attach(facts: &mut TypeScriptModuleFacts, imports: Vec<ModuleBinding>) {
    if imports.is_empty() {
        return;
    }
    let mut ids = FxHashMap::default();
    for mut binding in imports {
        ids.insert(binding.id, facts.bindings.len());
        binding.id = facts.bindings.len();
        facts.bindings.push(binding);
    }
    for binding in facts
        .imports
        .iter_mut()
        .flat_map(|import| &mut import.bindings)
    {
        if let Some(id) = ids.get(&binding.binding_id) {
            binding.binding_id = *id;
        }
    }
}

pub(super) fn split(
    binding: &mut ModuleBinding,
    import: oxc_span::Span,
    value: oxc_span::Span,
    types: Vec<super::BindingReference>,
) -> ModuleBinding {
    binding.span = value.into();
    binding.imported = false;
    binding.runtime = true;
    binding.type_only = false;
    ModuleBinding {
        id: binding.id,
        name: binding.name.clone(),
        scope_id: binding.scope_id,
        span: import.into(),
        imported: true,
        runtime: false,
        type_only: true,
        references: types,
        shadows: binding.shadows,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[test]
fn separate_namespaces_keep_annotations_and_calls_on_their_declarations() {
    let path = crate::test_support::rule_fixture_root("production-exports-only-used-by-tests")
        .join("separate-namespaces")
        .join("tests")
        .join("bindings.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = oxc_allocator::Allocator::default();
    let parsed = crate::ast::parse(&path, &allocator, &source, oxc_span::SourceType::ts());
    let facts = super::extract_with_arguments(&parsed.program, false);
    assert!(facts.diagnostics.is_empty(), "{:?}", facts.diagnostics);
    let import = &facts.bindings[facts.imports[0].bindings[0].binding_id];
    assert!(import.imported && import.type_only);
    assert_eq!(import.references.len(), 1);
    assert!(import.references[0].type_only);
    let function = facts
        .bindings
        .iter()
        .find(|b| b.name == "Label" && b.runtime)
        .unwrap();
    assert!(!function.imported);
    assert_eq!(function.references.len(), 1);
    assert!(function.references[0].runtime);
}
