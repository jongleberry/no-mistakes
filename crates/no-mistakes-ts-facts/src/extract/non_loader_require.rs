//! Identifies `require` call targets statically proven not to be module loaders.
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, Program, PropertyKey};
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SemanticBuilder, SymbolId};

mod members;

pub(super) fn collect(program: &Program<'_>) -> Vec<u32> {
    let built = SemanticBuilder::new().with_build_nodes(true).build(program);
    let semantic = &built.semantic;
    let scoping = semantic.scoping();
    let mut offsets = Vec::new();
    for node in semantic.nodes().iter() {
        match node.kind() {
            AstKind::CallExpression(call) => match unwrap_ts_wrappers(&call.callee) {
                Expression::Identifier(ident) if ident.name == "require" => {
                    if let Some(symbol) = scoping.get_reference(ident.reference_id()).symbol_id() {
                        if is_known_non_loader_binding(semantic, symbol, &mut Vec::new()) {
                            offsets.push(ident.span.start);
                        }
                    }
                }
                Expression::StaticMemberExpression(member)
                    if member.property.name == "require"
                        && members::is_known_non_loader_member(semantic, &member.object) =>
                {
                    offsets.push(member.property.span.start);
                }
                _ => {}
            },
            AstKind::JSXText(text) => {
                let start = text.span.start as usize;
                let end = text.span.end as usize;
                if let Some(slice) = program.source_text.get(start..end) {
                    for (rel, _) in slice.match_indices("require") {
                        offsets.push((start + rel) as u32);
                    }
                }
            }
            _ => {}
        }
    }
    offsets.sort_unstable();
    offsets.dedup();
    offsets
}

fn is_known_non_loader_binding(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    seen: &mut Vec<SymbolId>,
) -> bool {
    let scoping = semantic.scoping();
    if scoping.symbol_is_mutated(symbol) || seen.contains(&symbol) {
        return false;
    }
    seen.push(symbol);
    let result = match semantic.nodes().kind(scoping.symbol_declaration(symbol)) {
        AstKind::Function(_) | AstKind::Class(_) => true,
        AstKind::FormalParameter(param) => param
            .initializer
            .as_ref()
            .is_none_or(|expr| is_known_non_loader_value(semantic, expr, seen)),
        AstKind::VariableDeclarator(decl)
            if matches!(decl.id, BindingPattern::BindingIdentifier(_)) =>
        {
            decl.init
                .as_ref()
                .is_some_and(|expr| is_known_non_loader_value(semantic, expr, seen))
        }
        _ => false,
    };
    seen.pop();
    result
}

fn is_known_non_loader_value(
    semantic: &Semantic<'_>,
    expr: &Expression<'_>,
    seen: &mut Vec<SymbolId>,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_)
        | Expression::ObjectExpression(_)
        | Expression::ArrayExpression(_)
        | Expression::ClassExpression(_)
        | Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::TemplateLiteral(_) => true,
        Expression::Identifier(ident) => semantic
            .scoping()
            .get_reference(ident.reference_id())
            .symbol_id()
            .is_some_and(|symbol| is_known_non_loader_binding(semantic, symbol, seen)),
        _ => false,
    }
}

fn is_require_key(key: &PropertyKey<'_>) -> bool {
    matches!(key, PropertyKey::StaticIdentifier(id) if id.name == "require")
        || matches!(key, PropertyKey::StringLiteral(lit) if lit.value == "require")
}

#[cfg(test)]
#[path = "non_loader_require_tests.rs"]
mod tests;
