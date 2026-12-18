use super::{unwrap_ts_wrappers, Expression, Origin, ScopeVisitor};

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn parameter_path(
        &self,
        receiver: &Expression<'_>,
    ) -> Option<(u32, Vec<String>)> {
        let mut path = Vec::new();
        let mut root = unwrap_ts_wrappers(receiver);
        loop {
            root = match root {
                Expression::StaticMemberExpression(member) => {
                    path.push(member.property.name.to_string());
                    unwrap_ts_wrappers(&member.object)
                }
                Expression::ComputedMemberExpression(member) => {
                    let Expression::StringLiteral(key) = unwrap_ts_wrappers(&member.expression)
                    else {
                        return None;
                    };
                    path.push(no_mistakes_ts_facts::ast::js_literal(key).to_string());
                    unwrap_ts_wrappers(&member.object)
                }
                _ => break,
            };
        }
        let Expression::Identifier(id) = root else {
            return None;
        };
        let identity = self
            .binding(id.name.as_str())
            .and_then(|binding| binding.value_identity)?;
        path.reverse();
        Some((identity.get() - 1, path))
    }

    pub(super) fn member_origins(&self, receiver: &Expression<'_>) -> Vec<Origin> {
        let mut origins = self.receiver_origins(receiver);
        if origins.is_empty() && !self.executor_options.executor_type_names.is_empty() {
            if let Some((start, path)) = self.parameter_path(receiver) {
                if self.scoped.parameters.contains(start) {
                    origins.push(Origin::Binding(start, format!("\0{path:?}")));
                }
            }
        }
        origins
    }
}

// Keep replacements separate from receiver escapes. A later loop write cannot
// reach backward to a query before the loop.
pub(super) struct Replacement {
    parent: Vec<String>,
    key: Option<String>,
    branches: Vec<(Option<u32>, u32, bool)>,
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn parameter_replaced(
        &self,
        start: u32,
        path: &[String],
    ) -> bool {
        let Some(writes) = self.member_query_proof.replacements.get(&start) else {
            return false;
        };
        let branches = &self.call_fragment_state.param_append_branches;
        writes.iter().any(|write| {
            // A computed key may replace any child, but never the parent itself.
            path.strip_prefix(write.parent.as_slice())
                .and_then(|rest| rest.first())
                .is_some_and(|child| write.key.as_ref().is_none_or(|key| key == child))
                && !write
                    .branches
                    .iter()
                    .any(|&(owner, id, arm)| branches.contains(&(owner, id, !arm)))
        })
    }

    pub(in crate::embedded::walk) fn revoke_parameter_property(
        &mut self,
        receiver: &Expression<'_>,
        member: &oxc_ast::ast::MemberExpression<'_>,
    ) {
        if self.executor_options.executor_type_names.is_empty() {
            return;
        }
        let Some((start, parent)) = self.parameter_path(receiver) else {
            return;
        };
        if self.scoped.parameters.contains(start) {
            let key = member
                .static_property_name()
                .and_then(|name| name.as_str())
                .map(str::to_owned);
            self.member_query_proof
                .replacements
                .entry(start)
                .or_default()
                .push(Replacement {
                    parent,
                    key,
                    branches: self.call_fragment_state.param_append_branches.clone(),
                });
        }
    }
}
