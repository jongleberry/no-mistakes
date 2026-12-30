//! Oxc gives a type import and a same-named function one symbol. Keep its
//! index for runtime lookups and append the type after all semantic IDs.
use super::{ModuleBinding, TypeScriptModuleFacts};
use crate::fx::FxHashMap;
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_syntax::symbol::SymbolId;

// Oxc may normalize a resolved value-as-type reference to Type. The
// syntax still identifies the function in `typeof fn` and `typeof fn.member`.
pub(super) fn in_type_query(semantic: &Semantic<'_>, node: oxc_syntax::node::NodeId) -> bool {
    semantic
        .nodes()
        .ancestor_kinds(node)
        .take_while(|kind| !matches!(kind, AstKind::TSTypeParameterInstantiation(_)))
        .any(|kind| matches!(kind, AstKind::TSTypeQuery(_)))
}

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
mod tests;
