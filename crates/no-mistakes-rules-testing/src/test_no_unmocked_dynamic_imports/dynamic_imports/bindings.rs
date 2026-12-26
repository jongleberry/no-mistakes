use oxc_ast::AstKind;
use oxc_semantic::{ReferenceId, Semantic, SymbolId};
use std::collections::HashSet;

/// Unresolved references may be runner globals. Only exclude references
/// resolved to another binding, leaving sibling scopes unaffected.
pub(super) fn shadowed(semantic: &Semantic<'_>) -> HashSet<ReferenceId> {
    let scopes = semantic.scoping();
    scopes
        .symbol_ids()
        .filter(|&id| matches!(scopes.symbol_name(id), "vi" | "jest"))
        .filter(|&id| !framework_import(semantic, id))
        .flat_map(|id| scopes.get_resolved_reference_ids(id).iter().copied())
        .collect()
}

fn framework_import(semantic: &Semantic<'_>, id: SymbolId) -> bool {
    let node = semantic.scoping().symbol_declaration(id);
    let AstKind::ImportSpecifier(binding) = semantic.nodes().kind(node) else {
        return false;
    };
    let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(node) else {
        return false;
    };
    !import.import_kind.is_type()
        && !binding.import_kind.is_type()
        && matches!(
            (
                no_mistakes_ts_facts::ast::js_literal(&import.source).as_ref(),
                binding.imported.name().as_str(),
                binding.local.name.as_str(),
            ),
            ("vitest", "vi" | "vitest", "vi") | ("@jest/globals", "jest", "jest")
        )
}
