impl Flow<'_> {
    // For a plain guard && a truthy assignment, only the guard can exit
    // without entering the body. Unknown values may exit after the write.
    fn false_skips_assignment(&self, test: &Expression<'_>) -> bool {
        use crate::syntax_helpers::unwrap_ts_wrappers;
        use oxc_ast::ast::{AssignmentOperator, AssignmentTarget, LogicalOperator};

        let Expression::LogicalExpression(logical) = unwrap_ts_wrappers(test) else {
            return false;
        };
        let Expression::AssignmentExpression(assign) = unwrap_ts_wrappers(&logical.right) else {
            return false;
        };
        logical.operator == LogicalOperator::And
            && matches!(unwrap_ts_wrappers(&logical.left), Expression::Identifier(_))
            && assign.operator == AssignmentOperator::Assign
            && matches!(assign.left, AssignmentTarget::AssignmentTargetIdentifier(_))
            && match unwrap_ts_wrappers(&assign.right) {
                Expression::ObjectExpression(object) => object.properties.is_empty(),
                Expression::Identifier(id) => self.object_constants.contains(id.name.as_str()),
                _ => false,
            }
    }
}
