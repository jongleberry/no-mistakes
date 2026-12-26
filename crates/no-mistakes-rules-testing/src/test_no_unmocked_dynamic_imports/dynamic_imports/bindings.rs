use super::syntax;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, VariableDeclarator};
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
    let binding = match semantic.nodes().kind(node) {
        AstKind::ImportSpecifier(binding) => binding,
        AstKind::VariableDeclarator(declaration) => {
            return !semantic.scoping().symbol_is_mutated(id)
                && commonjs_binding(semantic, declaration, id);
        }
        _ => return false,
    };
    let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(node) else {
        return false;
    };
    !import.import_kind.is_type()
        && !binding.import_kind.is_type()
        && framework_export(
            no_mistakes_ts_facts::ast::js_literal(&import.source).as_ref(),
            binding.imported.name().as_str(),
            binding.local.name.as_str(),
        )
}

fn framework_export(source: &str, imported: &str, local: &str) -> bool {
    matches!(
        (source, imported, local),
        ("vitest", "vi" | "vitest", "vi") | ("@jest/globals", "jest", "jest")
    )
}

fn commonjs_binding(
    semantic: &Semantic<'_>,
    declaration: &VariableDeclarator<'_>,
    id: SymbolId,
) -> bool {
    let Some(value) = declaration.init.as_ref().map(unwrap_ts_wrappers) else {
        return false;
    };
    let local = semantic.scoping().symbol_name(id);
    match &declaration.id {
        BindingPattern::ObjectPattern(object) => {
            let Some(source) = required_module(semantic, value) else {
                return false;
            };
            object.properties.iter().any(|property| {
                let BindingPattern::BindingIdentifier(binding) = &property.value else {
                    return false;
                };
                binding.symbol_id.get() == Some(id)
                    && property.key.static_name().is_some_and(|name| {
                        name.as_str()
                            .is_some_and(|key| framework_export(&source, key, local))
                    })
            })
        }
        BindingPattern::BindingIdentifier(_) => {
            let Some(member) = value.as_member_expression() else {
                return false;
            };
            let Some(name) = member.static_property_name().and_then(|key| key.as_str()) else {
                return false;
            };
            required_module(semantic, unwrap_ts_wrappers(member.object()))
                .is_some_and(|source| framework_export(&source, name, local))
        }
        _ => false,
    }
}

fn required_module(semantic: &Semantic<'_>, value: &Expression<'_>) -> Option<String> {
    let Expression::CallExpression(call) = value else {
        return None;
    };
    let Expression::Identifier(loader) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if loader.name != "require" || !semantic.is_reference_to_global_variable(loader) {
        return None;
    }
    if call.optional || call.arguments.len() != 1
    {
        return None;
    }
    syntax::literal_arg(call.arguments.first()?)
}
