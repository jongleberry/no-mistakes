use super::super::{Origin, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn parameter_path(
        &self,
        receiver: &Expression<'_>,
    ) -> Option<(u32, Vec<String>)> {
        self.parameter_path_impl::<true>(receiver)
    }

    pub(super) fn parameter_identity(&self, receiver: &Expression<'_>) -> Option<u32> {
        self.parameter_path_impl::<false>(receiver)
            .map(|(start, _)| start)
    }

    fn parameter_path_impl<const COLLECT: bool>(
        &self,
        receiver: &Expression<'_>,
    ) -> Option<(u32, Vec<String>)> {
        let mut path = Vec::new();
        let mut root = unwrap_ts_wrappers(receiver);
        loop {
            root = match root {
                Expression::StaticMemberExpression(member) => {
                    if COLLECT {
                        path.push(member.property.name.to_string());
                    }
                    unwrap_ts_wrappers(&member.object)
                }
                Expression::ComputedMemberExpression(member) => {
                    let Expression::StringLiteral(key) = unwrap_ts_wrappers(&member.expression)
                    else {
                        return None;
                    };
                    if COLLECT {
                        path.push(no_mistakes_ts_facts::ast::js_literal(key).to_string());
                    }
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
        if COLLECT {
            path.reverse();
        }
        Some((identity.get() - 1, path))
    }

    pub(in crate::embedded::walk::executors::namespace) fn member_origins(
        &self,
        receiver: &Expression<'_>,
    ) -> Vec<Origin> {
        let mut origins = self.receiver_origins(receiver);
        if origins.is_empty()
            && !self.executor_options.executor_type_names.is_empty()
            && self.scoped.parameters.has_annotations()
        {
            if let Some((start, path)) = self.parameter_path(receiver) {
                if self.scoped.parameters.contains(start) {
                    origins.push(Origin::Binding(start, format!("\0{path:?}")));
                }
            }
        }
        origins
    }
}
