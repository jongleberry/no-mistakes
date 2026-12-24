use super::super::{ImportExpression, TypeScriptModuleFacts};
use super::{discarded, proven, wrapped, NodeId, Semantic};

/// Records what the code around an `import()` reads from the module.
pub(in super::super) fn collect(
    value: &ImportExpression<'_>,
    node: NodeId,
    semantic: &Semantic<'_>,
    facts: &mut TypeScriptModuleFacts,
) {
    let start = value.span.start;
    if discarded::unused(node, semantic) {
        facts.discarded_loads.insert(start);
    }
    if let Some(default_only) = wrapped::default_only(node, semantic) {
        facts.wrapped_dynamic_imports.insert(start, default_only);
    }
    let mut calls = Vec::new();
    if let Some(names) = proven(node, semantic, &mut calls) {
        facts.dynamic_import_selectors.push((start, names, calls));
        let unread = discarded::unread_names(node, semantic);
        if !unread.is_empty() {
            facts.unread_dynamic_names.insert(start, unread);
        }
    }
}
