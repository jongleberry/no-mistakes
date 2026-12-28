//! The uses of an imported literal list that cannot hand out a row or write
//! one: `.length`, `list[i].field`, `const row = list[key]`, numeric reads of
//! string lists, safe `.find` reads, and a field-only iteration callback.

use oxc_ast::ast::{BindingPattern, Expression, UnaryOperator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;

#[path = "find_read.rs"]
mod find_read;
#[path = "lookup.rs"]
pub(super) mod lookup;
#[path = "records.rs"]
mod records;

/// Methods whose result holds only what the callback returns, or nothing.
const METHODS: [&str; 5] = ["every", "findIndex", "forEach", "map", "some"];

/// Built-in searches return a primitive without sharing the array.
const SEARCHES: [&str; 2] = ["includes", "indexOf"];

/// The mutation scan follows arguments back to the list. Discount a hit
/// only for primitive string reads. Keep writes and object aliases blocked.
pub(super) fn only_reads_symbol(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    strings: bool,
    mutated: bool,
) -> bool {
    if mutated && !strings {
        return false;
    }
    references(semantic, symbol).all(|node| {
        let (id, parent) = parent(semantic, node);
        match parent {
            AstKind::StaticMemberExpression(member) => {
                let name = member.property.name.as_str();
                (!mutated || name == "length" || SEARCHES.contains(&name))
                    && reads_member(semantic, id, name, strings)
            }
            // An array spread copies primitive values into a fresh array.
            AstKind::SpreadElement(_) => {
                let container = semantic.nodes().parent_kind(id);
                strings && matches!(container, AstKind::ArrayExpression(_))
            }
            AstKind::ArrayExpression(_) => !strings && records::listed(semantic, id),
            AstKind::ComputedMemberExpression(member) => {
                member.object.span() == semantic.nodes().kind(node).span()
                    && if mutated {
                        find_read::safe_string_binding(semantic, id, true)
                    } else {
                        reads_element(semantic, id, &member.expression, strings)
                    }
            }
            AstKind::ForOfStatement(stmt) => {
                let span = semantic.nodes().kind(node).span();
                strings
                    && !stmt.r#await
                    && stmt.right.span().contains_inclusive(span)
                    && !stmt.left.span().contains_inclusive(span)
            }
            _ => false,
        }
    })
}

/// `list.method`, at `member`.
fn reads_member(semantic: &Semantic<'_>, member: NodeId, method: &str, strings: bool) -> bool {
    let callback = || field_callback(semantic, member, strings);
    (method == "length" && only_evaluated(semantic, member))
        || (strings && SEARCHES.contains(&method) && called(semantic, member))
        || ((METHODS.contains(&method) || (strings && method == "filter")) && callback())
        // A filtered list shares the rows, so it must be read the same way as
        // the list itself.
        || (method == "filter" && callback() && find_read::safe_filtered_binding(semantic, member))
        || (method == "find"
            && callback()
            && (strings || find_read::safe_found_row_binding(semantic, member)))
        || (!strings && records::copies_field(semantic, member))
}

/// `list[index]`, at `element`.
fn reads_element(
    semantic: &Semantic<'_>,
    element: NodeId,
    index: &Expression<'_>,
    strings: bool,
) -> bool {
    if strings {
        reads_field(semantic, element)
            || find_read::safe_string_binding(semantic, element, false)
            || (find_read::numeric_index(index) && only_evaluated(semantic, element))
    } else {
        reads_field(semantic, element) || find_read::safe_row_binding(semantic, element)
    }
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

/// `row.field`, evaluated only: the value is a string, so it shares nothing.
fn reads_field(semantic: &Semantic<'_>, row: NodeId) -> bool {
    let (field, kind) = parent(semantic, row);
    matches!(kind, AstKind::StaticMemberExpression(_)) && only_evaluated(semantic, field)
}

/// Whether the member at `node` is not written, deleted or called. A cast does
/// not change what a target writes to, so this looks through every TS wrapper.
/// A called member may be an inherited method that returns the row.
fn only_evaluated(semantic: &Semantic<'_>, mut node: NodeId) -> bool {
    let kind = loop {
        match semantic.nodes().parent_kind(node) {
            AstKind::ParenthesizedExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::TSInstantiationExpression(_)
            | AstKind::ChainExpression(_) => node = semantic.nodes().parent_id(node),
            kind => break kind,
        }
    };
    let span = semantic.nodes().kind(node).span();
    match kind {
        AstKind::UpdateExpression(_)
        | AstKind::ArrayAssignmentTarget(_)
        | AstKind::AssignmentTargetRest(_)
        | AstKind::AssignmentTargetWithDefault(_)
        | AstKind::AssignmentTargetPropertyProperty(_)
        | AstKind::ObjectAssignmentTarget(_) => false,
        AstKind::AssignmentExpression(assign) => assign.left.span() != span,
        AstKind::ForOfStatement(stmt) => stmt.left.span() != span,
        AstKind::ForInStatement(stmt) => stmt.left.span() != span,
        AstKind::UnaryExpression(unary) => unary.operator != UnaryOperator::Delete,
        AstKind::CallExpression(call) => call.callee.span() != span,
        AstKind::TaggedTemplateExpression(tagged) => tagged.tag.span() != span,
        _ => true,
    }
}

/// Whether the member at `node` is the thing being called.
fn called(semantic: &Semantic<'_>, node: NodeId) -> bool {
    matches!(parent(semantic, node).1, AstKind::CallExpression(call)
        if call.callee.span() == semantic.nodes().kind(node).span())
}

/// `list.map(row => row.field)`: the one argument is an inline arrow taking the
/// row. Unless the list holds only strings, every use of the row reads a field.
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
    let [param, ..] = arrow.params.items.as_slice() else {
        return false;
    };
    let BindingPattern::BindingIdentifier(row) = &param.pattern else {
        return false;
    };
    arrow.params.items.len() <= 2
        && arrow.params.rest.is_none()
        && (strings
            || row.symbol_id.get().is_some_and(|symbol| {
                references(semantic, symbol).all(|node| reads_field(semantic, node))
            }))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "reads_tests.rs"]
mod tests;
