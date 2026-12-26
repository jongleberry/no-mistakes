use super::super::Collector;
use super::member_path::{is_transparent_wrapper, MemberPath};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference};
use oxc_ast::AstKind;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;

fn is_unconditional_in_scope<'a>(
    mut parents: impl Iterator<Item = AstKind<'a>>,
    same_scope: bool,
    write_span: Span,
    use_span: Span,
) -> bool {
    if !same_scope || write_span.end > use_span.start {
        return false;
    }
    let Some(first) = parents.find(|kind| !is_transparent_wrapper(*kind)) else {
        return false;
    };
    if !matches!(first, AstKind::ExpressionStatement(_)) {
        return false;
    }
    for parent in parents {
        match parent {
            AstKind::BlockStatement(_) => continue,
            AstKind::Program(_) | AstKind::FunctionBody(_) => return true,
            _ => return false,
        }
    }
    false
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
        self.read_constants.cached_changed(symbol, || {
            let scope = self.bindings.semantic.scoping();
            let mut uses = scope.get_resolved_references(symbol);
            uses.any(|reference| self.changes(reference.node_id()).is_some())
        })
    }

    /// Returns `None` if no reference writes `name`'s binding, or `Some(invalidated)`
    /// containing the top-level properties unconditionally overwritten or deleted
    /// in the same scope before `name.span`.
    pub(super) fn const_writes(&self, name: &IdentifierReference<'ast>) -> Option<Vec<&'ast str>> {
        let symbol = self.bindings.symbol(name)?;
        let scope = self.bindings.semantic.scoping();
        let symbol_scope = scope.symbol_scope_id(symbol);
        let mut saw_write = false;
        let mut invalidated = Vec::new();
        for reference in scope.get_resolved_references(symbol) {
            let same_scope = reference.scope_id() == symbol_scope;
            if let Some(Some(prop)) = self.const_write(reference.node_id(), same_scope, name.span) {
                saw_write = true;
                if !invalidated.contains(&prop) {
                    invalidated.push(prop);
                }
            } else if self.changes(reference.node_id()).is_some() {
                saw_write = true;
            }
        }
        saw_write.then_some(invalidated)
    }

    /// Whether the file changes what `value` reads from: `base` in `base.test`.
    pub(super) fn reads_changed(&self, value: &Expression<'ast>) -> bool {
        let mut value = unwrap_ts_wrappers(value);
        while let Some(member) = value.as_member_expression() {
            value = unwrap_ts_wrappers(member.object());
        }
        matches!(value, Expression::Identifier(name) if self.is_changed(name))
    }

    /// Returns `Some(Some(prop))` only for an unconditional direct (`depth == 1`)
    /// overwrite or delete of `prop` in the same scope before `use_span`,
    /// `Some(None)` for any other write, or `None` if `reference` is not a write.
    fn const_write(
        &self,
        reference: NodeId,
        same_scope: bool,
        use_span: Span,
    ) -> Option<Option<&'ast str>> {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(reference).span();
        let mut path = MemberPath::new();
        let mut parents = nodes.ancestor_kinds(reference);
        for parent in parents.by_ref() {
            if is_transparent_wrapper(parent) || path.step(parent, span) {
                span = parent.span();
                continue;
            }
            let (write_span, direct_prop) = self.write_target(parent, span, &path)?;
            let invalidated = direct_prop
                .filter(|_| is_unconditional_in_scope(parents, same_scope, write_span, use_span));
            return Some(invalidated);
        }
        None
    }

    fn changes(&self, reference: NodeId) -> Option<(Span, Option<&'ast str>)> {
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
    ) -> Option<(Span, Option<&'ast str>)> {
        match parent {
            AstKind::AssignmentExpression(set) if path.has_member() && set.left.span() == span => {
                Some((set.span, path.direct_property()))
            }
            AstKind::UpdateExpression(upd) if path.has_member() => {
                Some((upd.span, path.direct_property()))
            }
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                Some((unary.span, path.direct_property()))
            }
            AstKind::CallExpression(call) if call.callee.span() == span => {
                path.is_mutating_call().then_some((call.span, None))
            }
            AstKind::CallExpression(call) => {
                self.assigns_to(call, span).then_some((call.span, None))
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
