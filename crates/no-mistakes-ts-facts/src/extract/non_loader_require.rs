//! Identifies `require` call targets statically proven not to be module loaders.
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, Program, PropertyKey, TSModuleReference};
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SemanticBuilder, SymbolId};

mod loaders;
mod members;

pub(super) struct RequireTargetOffsets {
    pub(super) non_loader: Vec<u32>,
    pub(super) proven_loader: Vec<u32>,
}

pub(super) fn collect(program: &Program<'_>) -> RequireTargetOffsets {
    let built = SemanticBuilder::new().with_build_nodes(true).build(program);
    let semantic = &built.semantic;
    let scoping = semantic.scoping();
    let imports = loaders::ModuleImports::collect(semantic);
    let mut non_loader = Vec::new();
    let mut proven_loader = Vec::new();
    for node in semantic.nodes().iter() {
        match node.kind() {
            AstKind::CallExpression(call) => match unwrap_ts_wrappers(&call.callee) {
                Expression::Identifier(ident) if ident.name == "require" => {
                    if let Some(symbol) = scoping.get_reference(ident.reference_id()).symbol_id() {
                        if is_known_non_loader_binding(semantic, symbol, &mut Vec::new()) {
                            non_loader.push(ident.span.start);
                        } else if loaders::is_proven_loader_binding(
                            semantic,
                            node.id(),
                            symbol,
                            &imports,
                        ) {
                            proven_loader.push(ident.span.start);
                        }
                    }
                }
                Expression::StaticMemberExpression(member) if member.property.name == "require" => {
                    if members::is_known_non_loader_member(semantic, node.id(), &member.object) {
                        non_loader.push(member.property.span.start);
                    } else if loaders::is_proven_loader_member(
                        semantic,
                        node.id(),
                        &member.object,
                        &imports,
                    ) {
                        proven_loader.push(member.property.span.start);
                    }
                }
                _ => {}
            },
            AstKind::TSImportEqualsDeclaration(decl) => {
                if let TSModuleReference::ExternalModuleReference(ext) = &decl.module_reference {
                    if decl.import_kind.is_type() {
                        non_loader.push(ext.span.start);
                    } else {
                        proven_loader.push(ext.span.start);
                    }
                }
            }
            AstKind::JSXText(text) => {
                let start = text.span.start as usize;
                let end = text.span.end as usize;
                if let Some(slice) = program.source_text.get(start..end) {
                    for (rel, _) in slice.match_indices("require") {
                        non_loader.push((start + rel) as u32);
                    }
                }
            }
            _ => {}
        }
    }
    non_loader.sort_unstable();
    non_loader.dedup();
    proven_loader.sort_unstable();
    proven_loader.dedup();
    RequireTargetOffsets {
        non_loader,
        proven_loader,
    }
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
