use super::super::Collector;
use super::constants::ConstWrites;
use super::member_path::{is_transparent_wrapper, write_guard, MemberPath, WriteGuard};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;

mod call_args;
mod effect;
mod writes;
pub(super) use call_args::is_commonjs_escaped_member;
pub(super) use effect::{classify_write_effect, WriteEffect};

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn is_changed(&self, name: &IdentifierReference<'ast>) -> bool {
        self.bindings
            .symbol(name)
            .is_some_and(|symbol| self.is_symbol_changed(symbol))
    }

    pub(super) fn is_symbol_changed(&self, symbol: SymbolId) -> bool {
        self.symbol_writes(symbol).any_write
    }

    pub(super) fn const_writes(&self, name: &IdentifierReference<'ast>) -> ConstWrites<'ast> {
        let Some(symbol) = self.bindings.symbol(name) else {
            return ConstWrites::None;
        };
        let writes = self.symbol_writes(symbol);
        if !writes.any_write {
            return ConstWrites::None;
        }
        if writes.alias_mutated
            || writes
                .opaque_before
                .is_some_and(|end| end <= name.span.start)
        {
            return ConstWrites::OpaqueMutation;
        }
        let invalidated = writes
            .direct_writes
            .into_iter()
            .filter_map(|(write_end, prop)| (write_end <= name.span.start).then_some(prop))
            .collect();
        let guarded = writes
            .guarded_writes
            .into_iter()
            .filter_map(|(write_end, prop, choice)| {
                (write_end <= name.span.start).then_some((prop, choice))
            })
            .collect();
        ConstWrites::Direct {
            invalidated,
            guarded,
        }
    }

    pub(super) fn reads_changed(&self, value: &Expression<'ast>) -> bool {
        let mut value = unwrap_ts_wrappers(value);
        while let Some(member) = value.as_member_expression() {
            value = unwrap_ts_wrappers(member.object());
        }
        matches!(value, Expression::Identifier(name) if self.is_changed(name))
    }

    fn classify_write(
        &self,
        symbol: SymbolId,
        reference: NodeId,
        in_nested_fn: bool,
        is_primitive: bool,
    ) -> Option<(u32, bool, WriteEffect<'ast>)> {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(reference).span();
        let mut path = MemberPath::new();
        let (mut wrapped, mut in_container) = (false, false);
        let mut parents = nodes.ancestor_kinds(reference);
        for parent in parents.by_ref() {
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            if !in_container && path.step(parent, span) {
                span = parent.span();
                continue;
            }
            if !is_primitive && !self.is_provably_primitive_member(symbol, &path) {
                if let Some(container) = self.value_wrapper_kind(parent, span) {
                    wrapped = true;
                    in_container |= container;
                    span = parent.span();
                    continue;
                }
            }
            let direct = self.direct_write_target(parent, span, &path, is_primitive, wrapped);
            if let Some((write_span, is_first_arg, is_array, force_opaque)) = direct {
                if in_nested_fn {
                    return Some((write_span.end, false, WriteEffect::Opaque));
                }
                let guard = write_guard(parents, write_span);
                let unconditional = matches!(guard, WriteGuard::Unconditional);
                let effect = if force_opaque {
                    WriteEffect::Opaque
                } else {
                    classify_write_effect(&path, is_first_arg, is_array, guard)
                };
                return Some((write_span.end, unconditional, effect));
            }
            if is_primitive || self.is_provably_primitive_member(symbol, &path) {
                return None;
            }
            let write_span = parent.span();
            if in_nested_fn {
                return (!self.is_safe_escape_parent(parent, parents, span, &path, true))
                    .then_some((write_span.end, false, WriteEffect::Opaque));
            }
            if self.is_safe_escape_parent(parent, std::iter::empty(), span, &path, false) {
                return None;
            }
            let guard = write_guard(parents, write_span);
            let unconditional = matches!(guard, WriteGuard::Unconditional);
            let effect = classify_write_effect(&path, true, false, guard);
            return Some((write_span.end, unconditional, effect));
        }
        None
    }

    fn direct_write_target(
        &self,
        parent: AstKind<'ast>,
        span: Span,
        path: &MemberPath<'ast>,
        is_primitive: bool,
        wrapped: bool,
    ) -> Option<(Span, bool, bool, bool)> {
        match parent {
            AstKind::AssignmentExpression(set) if path.has_member() && set.left.span() == span => {
                Some((set.span, wrapped, false, false))
            }
            AstKind::UpdateExpression(upd) if path.has_member() => {
                Some((upd.span, wrapped, false, false))
            }
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
                Some((unary.span, wrapped, false, false))
            }
            AstKind::CallExpression(call) if call.callee.span() == span => {
                if path.is_mutating_call() {
                    Some((call.span, wrapped, true, false))
                } else if !is_primitive
                    && path.has_member()
                    && !call_args::is_readonly_member_call(path)
                {
                    Some((call.span, true, false, path.depth() == 1))
                } else {
                    None
                }
            }
            AstKind::CallExpression(call) if !wrapped && self.mutates_first_arg(call, span) => {
                Some((call.span, true, false, false))
            }
            _ => None,
        }
    }

    /// Whether `call` is an unbound `Object.*` or `Reflect.*` mutator with the
    /// value at `span` as its target argument.
    pub(super) fn mutates_first_arg(&self, call: &CallExpression<'ast>, span: Span) -> bool {
        let Some(member) = call.callee.as_member_expression() else {
            return false;
        };
        let Expression::Identifier(object) = unwrap_ts_wrappers(member.object()) else {
            return false;
        };
        if self.bindings.symbol(object).is_some() {
            return false;
        }
        let Some(name) = member.static_property_name().and_then(|n| n.as_str()) else {
            return false;
        };
        let matched = match object.name.as_str() {
            "Object" => matches!(
                name,
                "assign" | "defineProperty" | "defineProperties" | "setPrototypeOf"
            ),
            "Reflect" => matches!(
                name,
                "set" | "defineProperty" | "deleteProperty" | "setPrototypeOf"
            ),
            _ => false,
        };
        matched
            && call
                .arguments
                .first()
                .is_some_and(|target| target.span() == span)
    }
}
