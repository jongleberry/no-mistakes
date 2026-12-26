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

pub(super) fn computed_key_str<'ast>(expr: &'ast Expression<'ast>) -> Option<&'ast str> {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(text) => text.value.as_str(),
        _ => None,
    }
}

pub(super) struct MemberPath<'ast> {
    first: Option<Option<&'ast str>>,
    last: Option<&'ast str>,
    depth: usize,
}

impl<'ast> MemberPath<'ast> {
    pub(super) fn new() -> Self {
        Self {
            first: None,
            last: None,
            depth: 0,
        }
    }

    pub(super) fn step(&mut self, parent: AstKind<'ast>, span: Span) -> bool {
        match parent {
            AstKind::StaticMemberExpression(read) if read.object.span() == span => {
                let name = read.property.name.as_str();
                self.first.get_or_insert(Some(name));
                self.last = Some(name);
                self.depth += 1;
                true
            }
            AstKind::ComputedMemberExpression(read) if read.object.span() == span => {
                self.first.get_or_insert(computed_key_str(&read.expression));
                self.last = Some("");
                self.depth += 1;
                true
            }
            _ => false,
        }
    }

    pub(super) fn target(&self, is_call: bool) -> Option<&'ast str> {
        if is_call && self.depth == 1 {
            None
        } else {
            self.first.flatten()
        }
    }

    pub(super) fn is_mutating_call(&self) -> bool {
        self.last.is_some_and(|name| CHANGING.contains(&name))
    }

    pub(super) fn has_member(&self) -> bool {
        self.depth > 0
    }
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
        uses.any(|reference| self.changes(reference.node_id()).is_some())
    }

    /// Top-level properties written on `name`'s binding (`None` means any
    /// property may have changed).
    pub(super) fn const_writes(&self, name: &IdentifierReference<'ast>) -> Vec<Option<&'ast str>> {
        let Some(symbol) = self.bindings.symbol(name) else {
            return Vec::new();
        };
        let scope = self.bindings.semantic.scoping();
        let mut writes = Vec::new();
        for reference in scope.get_resolved_references(symbol) {
            if let Some(prop) = self.changes(reference.node_id()) {
                if !writes.contains(&prop) {
                    writes.push(prop);
                }
            }
        }
        writes
    }

    /// Whether the file changes what `value` reads from: `base` in `base.test`.
    pub(super) fn reads_changed(&self, value: &Expression<'ast>) -> bool {
        let mut value = unwrap_ts_wrappers(value);
        while let Some(member) = value.as_member_expression() {
            value = unwrap_ts_wrappers(member.object());
        }
        matches!(value, Expression::Identifier(name) if self.is_changed(name))
    }

    /// Whether the statement around one use of a constant changes its value,
    /// returning the invalidated top-level property (`None` for any property).
    fn changes(&self, reference: NodeId) -> Option<Option<&'ast str>> {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(reference).span();
        let mut path = MemberPath::new();
        for parent in nodes.ancestor_kinds(reference) {
            if is_transparent_wrapper(parent) || path.step(parent, span) {
                span = parent.span();
                continue;
            }
            return self.write_target(parent, span, &path);
        }
        None
    }

    fn write_target(
        &self,
        parent: AstKind<'ast>,
        span: Span,
        path: &MemberPath<'ast>,
    ) -> Option<Option<&'ast str>> {
        match parent {
            AstKind::AssignmentExpression(set) if path.has_member() && set.left.span() == span => {
                Some(path.target(false))
            }
            AstKind::UpdateExpression(_) if path.has_member() => Some(path.target(false)),
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                Some(path.target(false))
            }
            AstKind::CallExpression(call) if call.callee.span() == span => {
                path.is_mutating_call().then(|| path.target(true))
            }
            AstKind::CallExpression(call) => {
                self.assigns_to(call, span).then(|| path.target(false))
            }
            _ => None,
        }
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
