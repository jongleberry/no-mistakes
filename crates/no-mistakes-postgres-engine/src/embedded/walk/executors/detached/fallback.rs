use super::{executor_receiver, unwrap_ts_wrappers, Expression, ScopeVisitor};

impl ScopeVisitor<'_> {
    pub(super) fn capture_fallback(
        &mut self,
        name: &str,
        left: &Expression<'_>,
        right: &Expression<'_>,
    ) -> bool {
        let Some(receiver) = executor_receiver(left, &self.executor_options.executor_names) else {
            return false;
        };
        let Expression::Identifier(id) = unwrap_ts_wrappers(right) else {
            return false;
        };
        if self.binding(id.name.as_str()).is_some()
            || !self.proven_executor(right)
            || self.namespace_expression(right)
        {
            return false;
        }
        let params = &self.scoped.parameters;
        let proven = self
            .parameter_path(receiver)
            .and_then(|(start, path)| params.request(start, path))
            .is_some_and(|request| request.proven_locally(&params.module));
        if !proven || !self.detached_receiver_proven(receiver) {
            return false;
        }
        self.capture_executor(name, self.receiver_origins(receiver), true, true);
        true
    }
}
