impl Flow<'_> {
    pub(in crate::extract) fn release_arguments(
        &mut self,
        active: &mut [Hold],
        receiver: &str,
        call: &oxc_ast::ast::CallExpression<'_>,
        exits: &mut Exits,
    ) -> bool {
        use crate::syntax_helpers::unwrap_ts_wrappers;
        use oxc_ast::ast::{Argument, AssignmentOperator, AssignmentTarget, Expression};

        let mut may_throw = false;
        for arg in &call.arguments {
            let value = match arg {
                Argument::SpreadElement(spread) => &spread.argument,
                _ => unwrap_ts_wrappers(arg.to_expression()),
            };
            if value.is_literal() && !matches!(arg, Argument::SpreadElement(_)) {
                continue;
            }
            may_throw = true;
            // A simple store follows evaluation of its RHS. Later arguments
            // see the committed store, even if they exit abruptly.
            let before_store = matches!(value, Expression::AssignmentExpression(assign)
                if assign.operator == AssignmentOperator::Assign
                && matches!(assign.left, AssignmentTarget::AssignmentTargetIdentifier(_))
                && !matches!(arg, Argument::SpreadElement(_))
                && super::extract_held_client_destructure_writes::written_identifiers(&assign.right).is_empty());
            if self.track_throws && before_store {
                exits.add(Exit::Throw, active, arg.span().start);
            }
            self.release_writes(active, receiver, value);
            if self.track_throws && !before_store {
                exits.add(Exit::Throw, active, arg.span().start);
            }
        }
        may_throw
    }
}
