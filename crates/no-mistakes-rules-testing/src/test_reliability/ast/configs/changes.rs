use super::super::Collector;
use super::constants::ConstWrites;
use super::member_path::{is_transparent_wrapper, write_guard, MemberPath, WriteGuard};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;

mod call_args;
mod effect;
mod writes;
pub(super) use call_args::{
    call_arg_position, is_commonjs_escaped_member, is_destructuring_or_loop_write,
    is_readonly_condition_parent, is_statement_parent,
};
pub(super) use effect::{classify_write_effect, WriteEffect};

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn is_changed(&self, name: &IdentifierReference<'ast>) -> bool {
        self.bindings
            .symbol(name)
            .is_some_and(|s| self.is_symbol_changed(s))
    }

    pub(super) fn is_symbol_changed(&self, symbol: SymbolId) -> bool {
        self.ensure_symbol_writes(symbol);
        self.read_constants
            .with_symbol_writes(symbol, |w| w.is_some_and(|w| w.any_write))
    }

    pub(super) fn is_imported_list_changed(&self, symbol: SymbolId) -> bool {
        self.ensure_symbol_writes(symbol);
        self.read_constants
            .with_symbol_writes(symbol, |w| w.is_some_and(|w| w.non_spread_write))
    }

    pub(super) fn const_writes(&self, name: &IdentifierReference<'ast>) -> ConstWrites<'ast> {
        let Some(symbol) = self.bindings.symbol(name) else {
            return ConstWrites::None;
        };
        let pos = if self.read_constants.include_post_writes.get()
            || self.is_deferred_or_loop_read(symbol, name)
        {
            u32::MAX
        } else {
            name.span.start
        };
        self.ensure_symbol_writes(symbol);
        self.read_constants.with_symbol_writes(symbol, |writes| {
            let Some(writes) = writes.filter(|w| w.any_write) else {
                return ConstWrites::None;
            };
            if writes.alias_mutated || writes.opaque_before.is_some_and(|end| end <= pos) {
                return ConstWrites::OpaqueMutation;
            }
            if writes.earliest_write.is_none_or(|end| end > pos) {
                return ConstWrites::None;
            }
            let (d, g) = (&writes.direct_writes, &writes.guarded_writes);
            let inv: Vec<_> = d.iter().filter(|w| w.0 <= pos).map(|w| w.1).collect();
            let grd: Vec<_> = g
                .iter()
                .filter(|w| w.0 <= pos)
                .map(|w| (w.1, w.2))
                .collect();
            self.read_constants
                .record_write_effects(inv.len() + grd.len());
            ConstWrites::Direct {
                invalidated: inv,
                guarded: grd,
            }
        })
    }

    fn root_ident<'a>(&self, value: &'a Expression<'ast>) -> Option<&'a IdentifierReference<'ast>> {
        let mut value = unwrap_ts_wrappers(value);
        while let Some(member) = value.as_member_expression() {
            value = unwrap_ts_wrappers(member.object());
        }
        match value {
            Expression::Identifier(name) => Some(name),
            _ => None,
        }
    }

    pub(super) fn reads_changed(&self, value: &Expression<'ast>) -> bool {
        self.root_ident(value).is_some_and(|n| self.is_changed(n))
    }

    pub(super) fn reads_imported_list_changed(&self, value: &Expression<'ast>) -> bool {
        self.root_ident(value)
            .and_then(|n| self.bindings.symbol(n))
            .is_some_and(|s| self.is_imported_list_changed(s))
    }

    fn classify_write(
        &self,
        symbol: SymbolId,
        reference: NodeId,
        in_nested_fn: bool,
        is_primitive: bool,
    ) -> Option<(u32, bool, WriteEffect<'ast>)> {
        let nodes = self.bindings.semantic.nodes();
        let (mut span, mut path) = (nodes.kind(reference).span(), MemberPath::new());
        let (mut wrapped, mut in_container, mut saw_array_spread) = (false, false, None::<Span>);
        let mut parents = nodes.ancestor_kinds(reference).peekable();
        while let Some(parent) = parents.next() {
            if is_transparent_wrapper(parent) || (!in_container && path.step(parent, span)) {
                span = parent.span();
                continue;
            }
            if !is_primitive && !self.is_provably_primitive_member(symbol, &path) {
                let gp = parents.peek().copied();
                let is_arr_spread = matches!(parent, AstKind::SpreadElement(s) if s.argument.span() == span)
                    && matches!(gp, Some(AstKind::ArrayExpression(_)));
                // The array iterates the member, not the object that owns it.
                if is_arr_spread && !in_container && path.has_member() {
                    return None;
                }
                if let Some(container) = self.value_wrapper_kind(parent, gp, span, true) {
                    if is_arr_spread && !self.is_unmutated_array_symbol(symbol) {
                        saw_array_spread.get_or_insert(parent.span());
                    }
                    (wrapped, in_container, span) = (true, in_container | container, parent.span());
                    continue;
                }
            }
            if let Some((write_span, is_first_arg, is_array, force_opaque)) =
                self.direct_write_target(symbol, parent, span, &path, is_primitive, wrapped)
            {
                if in_nested_fn {
                    return Some((write_span.end, false, WriteEffect::Opaque));
                }
                let guard = write_guard(parents, write_span);
                let unconditional = matches!(guard, WriteGuard::Unconditional);
                let effect = if force_opaque {
                    WriteEffect::Opaque
                } else {
                    let plain = is_array || self.is_plain_write_target_symbol(symbol, &path);
                    classify_write_effect(&path, is_first_arg, is_array, plain, guard)
                };
                return Some((write_span.end, unconditional, effect));
            }
            if is_primitive || self.is_provably_primitive_member(symbol, &path) {
                return saw_array_spread.map(|s| (s.end, false, WriteEffect::ArraySpread));
            }
            let (write_span, rest) = (parent.span(), parents.collect::<Vec<_>>());
            let ancestors = rest.iter().copied();
            if self.is_safe_escape_parent(symbol, parent, ancestors, span, &path, in_nested_fn) {
                return saw_array_spread.map(|s| (s.end, false, WriteEffect::ArraySpread));
            }
            if in_nested_fn {
                return Some((write_span.end, false, WriteEffect::Opaque));
            }
            let guard = write_guard(rest.into_iter(), write_span);
            let unconditional = matches!(guard, WriteGuard::Unconditional);
            return Some((write_span.end, unconditional, WriteEffect::Opaque));
        }
        saw_array_spread.map(|s| (s.end, false, WriteEffect::ArraySpread))
    }

    fn direct_write_target(
        &self,
        symbol: SymbolId,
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
                if path.is_mutating_call() && self.is_array_receiver_symbol(symbol, path) {
                    Some((call.span, wrapped, true, false))
                } else if !is_primitive && path.has_member() {
                    Some((call.span, true, false, true))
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
}
