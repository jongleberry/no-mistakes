use super::{bindings, factory};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, BindingPattern, Expression, VariableDeclarator};
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SymbolId};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Default)]
pub(super) struct HoistedCache {
    results: FxHashMap<SymbolId, bool>,
    visiting: FxHashSet<SymbolId>,
}

/// Proves a top-level `const` binding (with zero writes) is initialized either
/// by `vi.hoisted(() => isolated)` (plain or destructured) or an isolated expression.
pub(super) fn is_proven_const(
    symbol: SymbolId,
    semantic: &Semantic<'_>,
    cache: &mut HoistedCache,
) -> bool {
    if let Some(&cached) = cache.results.get(&symbol) {
        return cached;
    }
    if !cache.visiting.insert(symbol) {
        return false;
    }
    let ok = compute_proven_const(symbol, semantic, cache);
    cache.visiting.remove(&symbol);
    cache.results.insert(symbol, ok);
    ok
}

fn compute_proven_const(
    symbol: SymbolId,
    semantic: &Semantic<'_>,
    cache: &mut HoistedCache,
) -> bool {
    if !semantic.scoping().symbol_flags(symbol).is_const_variable()
        || semantic
            .scoping()
            .get_resolved_references(symbol)
            .any(|r| r.is_write())
    {
        return false;
    }
    let decl_node = semantic.scoping().symbol_declaration(symbol);
    let Some(declarator) = enclosing_top_level_declarator(decl_node, semantic) else {
        return false;
    };
    let Some(init) = declarator.init.as_ref().map(unwrap_ts_wrappers) else {
        return false;
    };
    if is_proven_hoisted_call(init, semantic, cache) {
        return pattern_has_no_computed_keys(&declarator.id);
    }
    factory::is_isolated_expr(init, semantic, cache)
        && matches!(declarator.id, BindingPattern::BindingIdentifier(_))
}

fn enclosing_top_level_declarator<'a>(
    mut node: oxc_semantic::NodeId,
    semantic: &'a Semantic<'a>,
) -> Option<&'a VariableDeclarator<'a>> {
    loop {
        match semantic.nodes().kind(node) {
            AstKind::VariableDeclarator(decl) => {
                let parent = semantic.nodes().parent_id(node);
                let grand = semantic.nodes().parent_id(parent);
                let top = matches!(
                    semantic.nodes().kind(parent),
                    AstKind::VariableDeclaration(_)
                ) && matches!(semantic.nodes().kind(grand), AstKind::Program(_));
                return top.then_some(decl);
            }
            AstKind::BindingIdentifier(_)
            | AstKind::ObjectPattern(_)
            | AstKind::BindingProperty(_)
            | AstKind::ArrayPattern(_) => {
                node = semantic.nodes().parent_id(node);
            }
            _ => return None,
        }
    }
}

fn pattern_has_no_computed_keys(pat: &BindingPattern<'_>) -> bool {
    match pat {
        BindingPattern::BindingIdentifier(_) => true,
        BindingPattern::ObjectPattern(obj) => {
            obj.rest.is_none()
                && obj
                    .properties
                    .iter()
                    .all(|p| !p.key.is_computed() && pattern_has_no_computed_keys(&p.value))
        }
        BindingPattern::ArrayPattern(arr) => {
            arr.rest.is_none()
                && arr.elements.iter().all(|e| {
                    e.as_binding_pattern()
                        .is_none_or(pattern_has_no_computed_keys)
                })
        }
        BindingPattern::AssignmentPattern(_) => false,
    }
}

fn is_proven_hoisted_call(
    expr: &Expression<'_>,
    semantic: &Semantic<'_>,
    cache: &mut HoistedCache,
) -> bool {
    let Expression::CallExpression(call) = expr else {
        return false;
    };
    if call.optional || call.arguments.len() != 1 {
        return false;
    }
    let Some(member) = unwrap_ts_wrappers(&call.callee).as_member_expression() else {
        return false;
    };
    if member.optional()
        || member.static_property_name().and_then(|n| n.as_str()) != Some("hoisted")
    {
        return false;
    }
    let Expression::Identifier(obj) = unwrap_ts_wrappers(member.object()) else {
        return false;
    };
    if !bindings::is_vitest_binding(obj, semantic) {
        return false;
    }
    let Some(Argument::ArrowFunctionExpression(func)) = call.arguments.first() else {
        return false;
    };
    !func.r#async
        && factory::is_isolated_factory(
            call.arguments.first().unwrap().as_expression().unwrap(),
            semantic,
            cache,
        )
}
