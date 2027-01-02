//! The mutation scan treats every argument as an escape. Override it only
//! when every value reference passes the list directly to a known reader.
//! Whole-row callbacks require string rows. Check destructuring separately.
#[path = "observed/each.rs"]
mod each;
pub(super) use each::only_each;
use no_mistakes_core::ast::js_literal;
use oxc_ast::ast::{BindingIdentifier, Expression};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;

pub(super) fn only_observed(semantic: &Semantic<'_>, binding: &BindingIdentifier<'_>) -> bool {
    binding.symbol_id.get().is_some_and(|symbol| {
        semantic
            .scoping()
            .get_resolved_references(symbol)
            .filter(|r| !r.is_type())
            .all(|reference| reader(semantic, reference.node_id()))
    })
}

fn reader(semantic: &Semantic<'_>, argument: NodeId) -> bool {
    let nodes = semantic.nodes();
    let AstKind::CallExpression(call) = nodes.parent_kind(argument) else {
        return false;
    };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return false;
    };
    let Expression::Identifier(receiver) = &member.object else {
        return false;
    };
    let scope = semantic.scoping();
    let symbol = scope.get_reference(receiver.reference_id()).symbol_id();
    match (member.property.name.as_str(), symbol) {
        ("log", None) if receiver.name == "console" => scope
            .root_unresolved_references()
            .get("console")
            .is_some_and(|refs| {
                refs.iter()
                    .all(|id| direct_call(semantic, scope.get_reference(*id).node_id()))
            }),
        ("each", Some(symbol)) => vitest(semantic, symbol),
        _ => false,
    }
}

fn vitest(semantic: &Semantic<'_>, symbol: SymbolId) -> bool {
    let scope = semantic.scoping();
    let nodes = semantic.nodes();
    let declaration = scope.symbol_declaration(symbol);
    matches!(nodes.kind(declaration), AstKind::ImportSpecifier(spec)
        if !spec.import_kind.is_type() && spec.imported.name() == "it")
        && matches!(nodes.parent_kind(declaration), AstKind::ImportDeclaration(import)
            if !import.import_kind.is_type() && js_literal(&import.source) == "vitest")
        && scope
            .get_resolved_references(symbol)
            .all(|r| r.is_type() || direct_call(semantic, r.node_id()))
}

// A replacement or escape of the reader itself invalidates its identity.
fn direct_call(semantic: &Semantic<'_>, id: NodeId) -> bool {
    let nodes = semantic.nodes();
    let callee = match nodes.parent_kind(id) {
        AstKind::StaticMemberExpression(_) => nodes.parent_id(id),
        _ => id,
    };
    matches!(nodes.parent_kind(callee), AstKind::CallExpression(call)
        if call.callee.span() == nodes.kind(callee).span())
}
