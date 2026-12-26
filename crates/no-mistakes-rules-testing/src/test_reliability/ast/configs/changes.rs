use super::super::Collector;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference};
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;

/// The list methods that change the list itself.
pub(super) const CHANGING: [&str; 9] = [
    "push",
    "unshift",
    "splice",
    "pop",
    "shift",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
];

pub(super) fn is_transparent_wrapper(parent: AstKind<'_>) -> bool {
    matches!(
        parent,
        AstKind::TSAsExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::ParenthesizedExpression(_)
            | AstKind::ChainExpression(_)
    )
}

impl<'ast> Collector<'_, 'ast> {
    /// Whether the file changes the object or list that a constant holds, as in
    /// `config.retries = 2`, `projects.push(...)` or `Object.assign(config, ...)`.
    /// A change through another function is not followed.
    pub(super) fn is_changed(&self, name: &IdentifierReference<'ast>) -> bool {
        self.bindings
            .symbol(name)
            .is_some_and(|symbol| self.is_symbol_changed(symbol))
    }

    pub(super) fn is_symbol_changed(&self, symbol: oxc_semantic::SymbolId) -> bool {
        let scope = self.bindings.semantic.scoping();
        let mut uses = scope.get_resolved_references(symbol);
        uses.any(|reference| self.changes(reference.node_id()))
    }

    /// Whether the file changes what `value` reads from: `base` in `base.test`.
    pub(super) fn reads_changed(&self, value: &Expression<'ast>) -> bool {
        let mut value = unwrap_ts_wrappers(value);
        while let Some(member) = value.as_member_expression() {
            value = unwrap_ts_wrappers(member.object());
        }
        matches!(value, Expression::Identifier(name) if self.is_changed(name))
    }

    /// Whether the statement around one use of a constant changes its value.
    fn changes(&self, reference: NodeId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(reference).span();
        // The last member that is read from the constant.
        let mut member = None;
        for parent in nodes.ancestor_kinds(reference) {
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            match parent {
                AstKind::StaticMemberExpression(read) => member = Some(read.property.name.as_str()),
                AstKind::ComputedMemberExpression(read) if read.object.span() == span => {
                    member = Some("");
                }
                AstKind::AssignmentExpression(set) => {
                    return member.is_some() && set.left.span() == span;
                }
                AstKind::UpdateExpression(_) => return member.is_some(),
                AstKind::UnaryExpression(unary) => return unary.operator == UnaryOperator::Delete,
                AstKind::CallExpression(call) if call.callee.span() == span => {
                    return member.is_some_and(|name| CHANGING.contains(&name));
                }
                AstKind::CallExpression(call) => return self.assigns_to(call, span),
                _ => return false,
            }
            span = parent.span();
        }
        false
    }

    /// Whether `call` is `Object.assign` with the value at `span` as its target.
    pub(super) fn assigns_to(&self, call: &CallExpression<'ast>, span: Span) -> bool {
        let Some(member) = call.callee.as_member_expression() else {
            return false;
        };
        let Expression::Identifier(object) = unwrap_ts_wrappers(member.object()) else {
            return false;
        };
        let name = member.static_property_name();
        object.name == "Object"
            && self.bindings.symbol(object).is_none()
            && name.is_some_and(|name| name.as_str() == Some("assign"))
            && call
                .arguments
                .first()
                .is_some_and(|target| target.span() == span)
    }
}
