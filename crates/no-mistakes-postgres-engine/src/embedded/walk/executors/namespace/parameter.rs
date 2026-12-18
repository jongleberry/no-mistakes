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
