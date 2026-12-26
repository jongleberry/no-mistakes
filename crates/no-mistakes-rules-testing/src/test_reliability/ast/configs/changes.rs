use super::super::Collector;
use super::constants::{ConstWrites, SymbolWrites};
use super::member_path::{is_transparent_wrapper, is_unconditional_in_scope, MemberPath};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;
use rustc_hash::FxHashSet;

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
        if writes.alias_mutated {
            return ConstWrites::AliasedMutation;
        }
        let mut invalidated = Vec::new();
        for (write_end, prop) in writes.direct_writes {
            if write_end <= name.span.start && !invalidated.contains(&prop) {
                invalidated.push(prop);
            }
        }
        ConstWrites::Direct(invalidated)
    }

    fn symbol_writes(&self, symbol: SymbolId) -> SymbolWrites<'ast> {
        let mut visiting = FxHashSet::default();
        self.symbol_writes_inner(symbol, &mut visiting).0
    }

    fn merge_alias_writes(
        &self,
        alias: SymbolId,
        visiting: &mut FxHashSet<SymbolId>,
        result: &mut SymbolWrites<'ast>,
        hit_cycle: &mut bool,
    ) {
        let (alias_writes, cycle) = self.symbol_writes_inner(alias, visiting);
        *hit_cycle |= cycle;
        if alias_writes.any_write {
            result.any_write = true;
            result.alias_mutated = true;
        }
    }

    fn symbol_writes_inner(
        &self,
        symbol: SymbolId,
        visiting: &mut FxHashSet<SymbolId>,
    ) -> (SymbolWrites<'ast>, bool) {
        if let Some(cached) = self.read_constants.get_symbol_writes(symbol) {
            return (cached, false);
        }
        if !visiting.insert(symbol) {
            return (SymbolWrites::default(), true);
        }
        let scope = self.bindings.semantic.scoping();
        let symbol_scope = scope.symbol_scope_id(symbol);
        let mut result = SymbolWrites::default();
        let mut hit_cycle = false;
        for reference in scope.get_resolved_references(symbol) {
            if let Some((write_end, prop)) =
                self.classify_write(reference.node_id(), reference.scope_id() == symbol_scope)
            {
                result.any_write = true;
                if let Some(p) = prop {
                    result.direct_writes.push((write_end, p));
                }
            }
            if let Some(alias_sym) = self.alias_target(reference.node_id()) {
                self.merge_alias_writes(alias_sym, visiting, &mut result, &mut hit_cycle);
            }
        }
        if let Some(Expression::Identifier(src)) = self
            .bindings
            .any_var_initializer(symbol)
            .map(unwrap_ts_wrappers)
        {
            if let Some(src_sym) = self.bindings.symbol(src) {
                self.merge_alias_writes(src_sym, visiting, &mut result, &mut hit_cycle);
            }
        }
        visiting.remove(&symbol);
        if !hit_cycle {
            self.read_constants
                .insert_symbol_writes(symbol, result.clone());
        }
        (result, hit_cycle)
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
        reference: NodeId,
        same_scope: bool,
    ) -> Option<(u32, Option<&'ast str>)> {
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
            let prop = direct_prop.filter(|_| is_unconditional_in_scope(parents, same_scope));
            return Some((write_span.end, prop));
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
