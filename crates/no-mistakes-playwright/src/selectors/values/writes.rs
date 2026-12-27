use super::always::always_runs;
use super::key::literal_key;
use super::sources::{effect, in_function, Effect};
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::Expression;
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;
use oxc_syntax::operator::{AssignmentOperator, UnaryOperator};
use oxc_syntax::symbol::SymbolId;
mod escapes;
pub(super) mod namespace;

/// How one name is written to anywhere in its file.
pub(super) struct Writes<'a> {
    /// One entry for each write to the name itself.
    pub(super) assigned: Vec<Assigned<'a>>,
    /// `name.key = ...`, `delete name.key`, `name[key]++` or `Object.assign(name, ...)`.
    pub(super) member: bool,
    pub(super) unknown_key: bool,
    pub(super) escaped: bool,
    /// The keys of those member writes that name one.
    pub(super) keys: FxHashSet<String>,
}

pub(super) struct Assigned<'a> {
    /// Right side of a plain or logical assignment, when present.
    pub(super) value: Option<&'a Expression<'a>>,
    pub(super) effect: Effect,
}

pub(super) fn of<'a>(semantic: &Semantic<'a>, symbol: SymbolId) -> Writes<'a> {
    let mut writes = Writes {
        assigned: Vec::new(),
        member: false,
        unknown_key: false,
        escaped: false,
        keys: FxHashSet::default(),
    };
    let start = |node: NodeId| semantic.nodes().kind(node).span().start;
    let reads: Vec<NodeId> = semantic
        .symbol_references(symbol)
        .filter(|reference| !reference.is_write())
        .map(|reference| reference.node_id())
        .collect();
    // A write in a function runs when that is called, so it comes last.
    let mut later = Vec::new();
    for reference in semantic.symbol_references(symbol) {
        let node = reference.node_id();
        writes.escaped |= !reference.is_type() && escapes::object(semantic, node);
        if reference.is_write() {
            // Where a function declaration stands says nothing of when it runs.
            let (hoisted, placed): (Vec<NodeId>, Vec<NodeId>) = reads
                .iter()
                .partition(|read| in_hoisted(semantic, symbol, **read, node));
            let always = placed.iter().all(|read| start(*read) > start(node))
                && always_runs(semantic, symbol, node);
            let effect = match effect(semantic, symbol, node, always) {
                Effect::Replace if !hoisted.is_empty() => Effect::Unsettle,
                effect => effect,
            };
            let write = Assigned {
                value: right_side(semantic, node),
                effect,
            };
            if in_function(semantic, symbol, node) {
                later.push(write);
            } else {
                writes.assigned.push(write);
            }
        }
        if writes_member(semantic, node) {
            writes.member = true;
            let key = member_key(semantic, node);
            writes.unknown_key |= key.is_none();
            writes.keys.extend(key);
        }
    }
    writes.assigned.append(&mut later);
    writes
}

/// Whether the read stands in a function declaration below the name's scope
/// that does not also hold the write.
fn in_hoisted(semantic: &Semantic<'_>, symbol: SymbolId, read: NodeId, write: NodeId) -> bool {
    let nodes = semantic.nodes();
    let scoping = semantic.scoping();
    let scope = scoping.get_node_id(scoping.symbol_scope_id(symbol));
    let write = nodes.kind(write).span();
    let mut node = read;
    loop {
        node = nodes.parent_id(node);
        match nodes.kind(node) {
            _ if node == scope => return false,
            AstKind::Function(function) if function.is_declaration() => {
                let span = function.span;
                if write.start < span.start || span.end < write.end {
                    return true;
                }
            }
            AstKind::Program(_) => return false,
            _ => {}
        }
    }
}

fn right_side<'a>(semantic: &Semantic<'a>, reference: NodeId) -> Option<&'a Expression<'a>> {
    let target = semantic.nodes().kind(reference).span();
    match semantic.nodes().parent_kind(reference) {
        AstKind::AssignmentExpression(assignment)
            if assignment.left.span() == target
                && (assignment.operator == AssignmentOperator::Assign
                    || assignment.operator.is_logical()) =>
        {
            Some(&assignment.right)
        }
        _ => None,
    }
}

/// `let id = null` and `id = undefined` add no string and hide none.
pub(super) fn is_no_value(expression: &Expression<'_>) -> bool {
    matches!(expression, Expression::NullLiteral(_))
        || matches!(expression, Expression::Identifier(id) if id.name == "undefined")
}

/// `key` of `name.key` or `name["key"]`, through any TypeScript wrapper.
fn member_key(semantic: &Semantic<'_>, reference: NodeId) -> Option<String> {
    let nodes = semantic.nodes();
    let mut node = reference;
    loop {
        match nodes.parent_kind(node) {
            AstKind::StaticMemberExpression(member) => {
                return Some(member.property.name.to_string());
            }
            AstKind::ComputedMemberExpression(member) => {
                return literal_key(&member.expression);
            }
            AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::ParenthesizedExpression(_) => node = nodes.parent_id(node),
            _ => return None,
        }
    }
}

fn writes_member(semantic: &Semantic<'_>, reference: NodeId) -> bool {
    let nodes = semantic.nodes();
    let mut node = reference;
    let mut saw_member = false;
    loop {
        let span = nodes.kind(node).span();
        let is_object = match nodes.parent_kind(node) {
            AstKind::StaticMemberExpression(member) if member.object.span() == span => {
                saw_member = true;
                true
            }
            AstKind::ComputedMemberExpression(member) if member.object.span() == span => {
                saw_member = true;
                true
            }
            AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::ParenthesizedExpression(_) => true,
            _ => false,
        };
        if !is_object {
            break;
        }
        node = nodes.parent_id(node);
    }
    let span = nodes.kind(node).span();
    if !saw_member {
        return matches!(
            nodes.parent_kind(node),
            AstKind::CallExpression(call)
                if call.callee.is_specific_member_access("Object", "assign")
                    && call.arguments.first().is_some_and(|first| first.span() == span)
        );
    }
    match nodes.parent_kind(node) {
        AstKind::AssignmentExpression(assignment) => assignment.left.span() == span,
        AstKind::ForOfStatement(statement) => statement.left.span() == span,
        AstKind::ForInStatement(statement) => statement.left.span() == span,
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::Delete,
        AstKind::UpdateExpression(_)
        | AstKind::ArrayAssignmentTarget(_)
        | AstKind::AssignmentTargetWithDefault(_)
        | AstKind::AssignmentTargetRest(_)
        | AstKind::AssignmentTargetPropertyProperty(_) => true,
        _ => false,
    }
}
#[cfg(test)]
mod tests;
