//! Which helper a recorded call names.

use super::super::ScopeVisitor;
use super::HelperCallee;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn resolve_inventory_callee(
        &self,
        callee: &Expression<'_>,
    ) -> Option<HelperCallee> {
        match unwrap_ts_wrappers(callee) {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if let Some((scope_index, binding)) = self
                    .scopes
                    .iter()
                    .enumerate()
                    .rev()
                    .find_map(|(index, scope)| scope.get(name).map(|binding| (index, binding)))
                {
                    let scoped_start = self
                        .inventory_fn_starts
                        .get(&(scope_index, name.to_owned()))
                        .copied()
                        .or_else(|| binding.value_identity.map(|id| id.get() - 1));
                    if let Some(start) = scoped_start {
                        if self.inventory_helpers.scoped.contains_key(&start) {
                            return Some(HelperCallee::LocalFn(start));
                        }
                    }
                    if scope_index != 0 {
                        return None;
                    }
                }
                Some(HelperCallee::Name(name.to_owned()))
            }
            Expression::StaticMemberExpression(member) if !member.optional => {
                let Expression::Identifier(ns) = unwrap_ts_wrappers(&member.object) else {
                    return None;
                };
                if self.binding(ns.name.as_str()).is_some() {
                    return None;
                }
                if self.constant_namespaces.contains(ns.name.as_str()) {
                    return Some(HelperCallee::Member(
                        ns.name.to_string(),
                        member.property.name.to_string(),
                    ));
                }
                matches!(
                    member.property.name.as_str(),
                    "get" | "has" | "set" | "delete"
                )
                .then(|| {
                    HelperCallee::CollectionMethod(
                        ns.name.to_string(),
                        member.property.name.to_string(),
                    )
                })
            }
            _ => None,
        }
    }
}

pub(in crate::embedded::walk) fn rest_is_opaque(
    rest: &[oxc_ast::ast::ObjectPropertyKind<'_>],
) -> bool {
    use oxc_ast::ast::ObjectPropertyKind;
    rest.iter().any(|p| match p {
        ObjectPropertyKind::SpreadProperty(_) => true,
        ObjectPropertyKind::ObjectProperty(p) => p.key.is_computed(),
        ObjectPropertyKind::MethodProperty(m) => m.key.is_computed(),
    })
}

pub(in crate::embedded::walk) fn rest_shadows_key(
    rest: &[oxc_ast::ast::ObjectPropertyKind<'_>],
    prop_name: &str,
) -> bool {
    use oxc_ast::ast::ObjectPropertyKind;
    rest.iter().any(|p| match p {
        ObjectPropertyKind::ObjectProperty(p) => p
            .key
            .static_name()
            .is_some_and(|n| n.as_str() == Some(prop_name)),
        ObjectPropertyKind::MethodProperty(m) => m
            .key
            .static_name()
            .is_some_and(|n| n.as_str() == Some(prop_name)),
        ObjectPropertyKind::SpreadProperty(_) => false,
    })
}

impl ScopeVisitor<'_> {
    #[expect(
        clippy::too_many_arguments,
        reason = "forwards call-site context from invocation walk"
    )]
    pub(super) fn record_spread_argument(
        &mut self,
        call: &oxc_ast::ast::CallExpression<'_>,
        callee: &Option<HelperCallee>,
        callee_name: &str,
        arg_index: usize,
        allow_client: bool,
        spread_arg: &Expression<'_>,
        rest: &[oxc_ast::ast::ObjectPropertyKind<'_>],
        positioned: bool,
    ) {
        if let Some(fact) =
            self.transaction_argument_fact(call, spread_arg, callee_name, arg_index, allow_client)
        {
            self.push_inventory_invocation(call, None, None, fact);
            return;
        }
        let Expression::Identifier(id) = super::unwrap_empty_object_fallback(spread_arg) else {
            return;
        };
        let vars = super::super::transaction::options::option_vars(self, id);
        if vars.is_empty() {
            return;
        }
        if rest_is_opaque(rest) {
            for (mut fact, _) in vars {
                self.finish_inventory_fact(call, callee_name, &mut fact);
                self.push_inventory_invocation(call, None, None, fact);
            }
            return;
        }
        for (mut fact, prop_name) in vars {
            if rest_shadows_key(rest, &prop_name) {
                continue;
            }
            self.finish_inventory_fact(call, callee_name, &mut fact);
            let slot =
                positioned.then_some(super::ExecutorSlot::OptionProperty(arg_index, prop_name));
            self.push_inventory_invocation(call, callee.clone(), slot, fact);
        }
    }
}
