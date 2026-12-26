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
