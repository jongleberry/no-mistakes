//! The uses of an imported literal list that cannot hand out a row or write
//! one: `.length`, `list[i].field`, and a field-only iteration callback.

use oxc_ast::ast::{BindingIdentifier, BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;

/// Methods whose result holds only what the callback returns, or nothing.
const METHODS: [&str; 5] = ["every", "findIndex", "forEach", "map", "some"];

/// `strings` says the list holds only strings, which nothing can write through,
/// so any one-parameter callback over them is a read.
pub(super) fn only_reads(
    semantic: &Semantic<'_>,
    binding: &BindingIdentifier<'_>,
    strings: bool,
) -> bool {
    binding
        .symbol_id
        .get()
        .is_some_and(|symbol| only_reads_symbol(semantic, symbol, strings))
}

pub(super) fn only_reads_symbol(semantic: &Semantic<'_>, symbol: SymbolId, strings: bool) -> bool {
    references(semantic, symbol).all(|node| {
        let (id, parent) = parent(semantic, node);
        match parent {
            AstKind::StaticMemberExpression(member) => {
                let method = member.property.name.as_str();
                method == "length"
                    || (strings && method == "includes")
                    || ((METHODS.contains(&method) || (strings && method == "filter"))
                        && field_callback(semantic, id, strings))
            }
            AstKind::ComputedMemberExpression(member) => {
                member.object.span() == semantic.nodes().kind(node).span()
                    && reads_field(semantic, id)
            }
            _ => false,
        }
    })
}

/// Value references only: `typeof list` in a type cannot write.
fn references<'s>(
    semantic: &'s Semantic<'_>,
    symbol: SymbolId,
) -> impl Iterator<Item = NodeId> + 's {
    semantic
        .scoping()
        .get_resolved_references(symbol)
        .filter(|reference| !reference.is_type())
        .map(|reference| reference.node_id())
}

/// The nearest ancestor that is not a wrapper with no effect on the value.
/// A cast is not skipped, so it refuses.
fn parent<'a>(semantic: &Semantic<'a>, mut node: NodeId) -> (NodeId, AstKind<'a>) {
    loop {
        node = semantic.nodes().parent_id(node);
        match semantic.nodes().kind(node) {
            AstKind::ParenthesizedExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::ChainExpression(_) => {}
            kind => return (node, kind),
        }
    }
}

fn reads_field(semantic: &Semantic<'_>, row: NodeId) -> bool {
    matches!(parent(semantic, row).1, AstKind::StaticMemberExpression(_))
}

/// `list.map(row => row.field)`: the one argument is an inline arrow taking the
/// row, and every use of the row reads a field.
fn field_callback(semantic: &Semantic<'_>, member: NodeId, strings: bool) -> bool {
    let AstKind::CallExpression(call) = parent(semantic, member).1 else {
        return false;
    };
    let [argument] = call.arguments.as_slice() else {
        return false;
    };
    let Some(Expression::ArrowFunctionExpression(arrow)) = argument.as_expression() else {
        return false;
    };
    let [param] = arrow.params.items.as_slice() else {
        return false;
    };
    let BindingPattern::BindingIdentifier(row) = &param.pattern else {
        return false;
    };
    arrow.params.rest.is_none()
        && (strings
            || row.symbol_id.get().is_some_and(|symbol| {
                references(semantic, symbol).all(|node| reads_field(semantic, node))
            }))
}
