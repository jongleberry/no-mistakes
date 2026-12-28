use super::extract::VitestImports;
use oxc_ast::{ast::BindingPattern, AstKind};
use oxc_semantic::SymbolId;
use rustc_hash::FxHashSet;

// An object spread shares nested arrays with its source. Follow bindings
// holding the copy too, so writes through any of them invalidate the source.
pub(super) fn safe_object(imports: &VitestImports<'_, '_>, symbol: SymbolId) -> bool {
    let semantic = imports.semantic;
    let scope = semantic.scoping();
    let mut pending = vec![symbol];
    let mut seen = FxHashSet::default();
    while let Some(binding) = pending.pop() {
        if !seen.insert(binding) {
            continue;
        }
        if !scope.symbol_redeclarations(binding).is_empty() {
            return false;
        }
        for reference in scope.get_resolved_references(binding) {
            if reference.is_type() {
                continue;
            }
            let mut ancestors = semantic.nodes().ancestor_kinds(reference.node_id());
            if reference.is_write() || !matches!(ancestors.next(), Some(AstKind::SpreadElement(_)))
            {
                return false;
            }
            match ancestors.next() {
                Some(AstKind::ArrayExpression(_)) => continue,
                Some(AstKind::ObjectExpression(_)) => {
                    if !track_copy(imports, ancestors, &mut pending) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
    }
    true
}

fn track_copy<'a>(
    imports: &VitestImports<'_, 'a>,
    ancestors: impl Iterator<Item = AstKind<'a>>,
    pending: &mut Vec<SymbolId>,
) -> bool {
    for ancestor in ancestors {
        match ancestor {
            AstKind::VariableDeclarator(decl) => {
                let BindingPattern::BindingIdentifier(name) = &decl.id else {
                    return false;
                };
                let Some(symbol) = name.symbol_id.get() else {
                    return false;
                };
                pending.push(symbol);
                return true;
            }
            AstKind::ObjectProperty(_)
            | AstKind::ObjectExpression(_)
            | AstKind::ArrayExpression(_)
            | AstKind::SpreadElement(_)
            | AstKind::ParenthesizedExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::TSInstantiationExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_) => {}
            AstKind::CallExpression(call) if imports.wrapped_object(call).is_some() => {}
            AstKind::ReturnStatement(_)
            | AstKind::ExportDefaultDeclaration(_)
            | AstKind::ArrowFunctionExpression(_) => return true,
            _ => return false,
        }
    }
    false
}

// Spreading a literal string array passes values, never the array itself.
pub(super) fn safe_array(imports: &VitestImports<'_, '_>, symbol: SymbolId) -> bool {
    let semantic = imports.semantic;
    let scope = semantic.scoping();
    scope.symbol_redeclarations(symbol).is_empty()
        && scope.get_resolved_references(symbol).all(|reference| {
            reference.is_type()
                || (!reference.is_write()
                    && matches!(
                        semantic.nodes().parent_kind(reference.node_id()),
                        AstKind::SpreadElement(_)
                    ))
        })
}
