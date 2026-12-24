use super::{parent, AstKind, Expression, GetSpan, NodeId, Semantic};
use oxc_syntax::symbol::SymbolId;

/// Whether the function that receives `() => import("x")` reads only the
/// default export of the module. `None` when the promise is not the result of
/// a callback passed straight to a call.
pub(super) fn default_only(import: NodeId, semantic: &Semantic<'_>) -> Option<bool> {
    let (mut id, mut kind) = parent(import, semantic)?;
    if matches!(kind, AstKind::AwaitExpression(_)) {
        (id, kind) = parent(id, semantic)?;
    }
    let callback = match kind {
        AstKind::ArrowFunctionExpression(function) if function.is_expression() => id,
        AstKind::ReturnStatement(_) => semantic.nodes().ancestors(id).find_map(|node| {
            matches!(
                node.kind(),
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
            )
            .then(|| node.id())
        })?,
        _ => return None,
    };
    let span = semantic.nodes().kind(callback).span();
    let AstKind::CallExpression(call) = parent(callback, semantic)?.1 else {
        return None;
    };
    call.arguments
        .iter()
        .any(|argument| argument.span().contains_inclusive(span))
        .then(|| default_loader(&call.callee, semantic))
}

/// React `lazy` and the default export of `next/dynamic`.
fn default_loader(callee: &Expression<'_>, semantic: &Semantic<'_>) -> bool {
    match callee.get_inner_expression() {
        Expression::Identifier(callee) => {
            let import = imported(callee.reference_id.get(), semantic);
            import.is_some_and(|(source, name)| {
                matches!(
                    (source, name.as_deref()),
                    ("react", Some("lazy")) | ("next/dynamic", Some("default"))
                )
            })
        }
        Expression::StaticMemberExpression(member) if member.property.name == "lazy" => {
            let Expression::Identifier(object) = member.object.get_inner_expression() else {
                return false;
            };
            let import = imported(object.reference_id.get(), semantic);
            import.is_some_and(|(source, name)| {
                source == "react" && matches!(name.as_deref(), None | Some("default"))
            })
        }
        _ => false,
    }
}

/// The module and export name an identifier is imported from; no name for a
/// namespace import.
fn imported<'a>(
    reference: Option<oxc_syntax::reference::ReferenceId>,
    semantic: &Semantic<'a>,
) -> Option<(&'a str, Option<String>)> {
    let symbol: SymbolId = semantic.scoping().get_reference(reference?).symbol_id()?;
    let specifier = semantic.scoping().symbol_declaration(symbol);
    let name = match semantic.nodes().kind(specifier) {
        AstKind::ImportSpecifier(value) => Some(super::super::name(&value.imported)),
        AstKind::ImportDefaultSpecifier(_) => Some("default".to_string()),
        AstKind::ImportNamespaceSpecifier(_) => None,
        _ => return None,
    };
    let AstKind::ImportDeclaration(declaration) = semantic.nodes().parent_kind(specifier) else {
        return None;
    };
    Some((declaration.source.value.as_str()?, name))
}
