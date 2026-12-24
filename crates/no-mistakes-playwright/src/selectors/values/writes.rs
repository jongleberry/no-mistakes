use super::always::always_runs;
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::Expression;
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;
use oxc_syntax::operator::{AssignmentOperator, UnaryOperator};
use oxc_syntax::symbol::SymbolId;

/// How one name is written to anywhere in its file.
pub(super) struct Writes<'a> {
    /// One entry for each write to the name itself.
    pub(super) assigned: Vec<Assigned<'a>>,
    /// `name.key = ...`, `delete name.key`, `name[key]++` or `Object.assign(name, ...)`.
    pub(super) member: bool,
    /// The keys of those member writes that name one.
    pub(super) keys: FxHashSet<String>,
}

impl Writes<'_> {
    /// Whether the first value is gone wherever the name is read.
    pub(super) fn replaced(&self) -> bool {
        self.assigned.iter().any(|write| write.always)
    }
}

pub(super) struct Assigned<'a> {
    /// The right side of a plain or logical assignment; `++`, `+=`,
    /// destructuring and a loop head give none.
    pub(super) value: Option<&'a Expression<'a>>,
    /// It runs each time, and nothing reads the name before it.
    pub(super) always: bool,
}

pub(super) fn of<'a>(semantic: &Semantic<'a>, symbol: SymbolId) -> Writes<'a> {
    let mut writes = Writes {
        assigned: Vec::new(),
        member: false,
        keys: FxHashSet::default(),
    };
    let start = |node: NodeId| semantic.nodes().kind(node).span().start;
    let first_read = semantic
        .symbol_references(symbol)
        .filter(|reference| !reference.is_write())
        .map(|reference| start(reference.node_id()))
        .min();
    for reference in semantic.symbol_references(symbol) {
        let node = reference.node_id();
        if reference.is_write() {
            writes.assigned.push(Assigned {
                value: right_side(semantic, node),
                always: first_read.is_none_or(|read| read > start(node))
                    && always_runs(semantic, symbol, node),
            });
        }
        if writes_member(semantic, node) {
            writes.member = true;
            writes.keys.extend(member_key(semantic, node));
        }
    }
    writes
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
                return match &member.expression {
                    Expression::StringLiteral(key) => {
                        Some(crate::ast::js_literal(key).into_owned())
                    }
                    _ => None,
                };
            }
            AstKind::TSAsExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::ParenthesizedExpression(_) => node = nodes.parent_id(node),
            _ => return None,
        }
    }
}

fn writes_member(semantic: &Semantic<'_>, reference: NodeId) -> bool {
    let nodes = semantic.nodes();
    let mut node = reference;
    loop {
        let span = nodes.kind(node).span();
        let is_object = match nodes.parent_kind(node) {
            AstKind::StaticMemberExpression(member) => member.object.span() == span,
            AstKind::ComputedMemberExpression(member) => member.object.span() == span,
            AstKind::TSAsExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::ParenthesizedExpression(_) => true,
            _ => false,
        };
        if !is_object {
            break;
        }
        node = nodes.parent_id(node);
    }
    let span = nodes.kind(node).span();
    if node == reference {
        return matches!(
            nodes.parent_kind(node),
            AstKind::CallExpression(call)
                if call.callee.is_specific_member_access("Object", "assign")
                    && call.arguments.first().is_some_and(|first| first.span() == span)
        );
    }
    match nodes.parent_kind(node) {
        AstKind::AssignmentExpression(assignment) => assignment.left.span() == span,
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::Delete,
        AstKind::UpdateExpression(_)
        | AstKind::ArrayAssignmentTarget(_)
        | AstKind::AssignmentTargetWithDefault(_)
        | AstKind::AssignmentTargetRest(_)
        | AstKind::AssignmentTargetPropertyProperty(_) => true,
        _ => false,
    }
}
