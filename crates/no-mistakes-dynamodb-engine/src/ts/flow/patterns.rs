use crate::flow_index::FlowIndex;
use oxc_ast::ast::{AssignmentTarget, Expression, IdentifierReference, MemberExpression};
use oxc_ast_visit::Visit;

struct PatternNames<'f>(&'f mut FlowIndex);

impl<'a> Visit<'a> for PatternNames<'_> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.0.clear_carried_at(id.span.start);
        self.0.write_untracked(id.name.as_str());
    }

    // Defaults, computed keys and the object of a member are reads.
    fn visit_expression(&mut self, _: &Expression<'a>) {}
    fn visit_member_expression(&mut self, _: &MemberExpression<'a>) {}
}

impl FlowIndex {
    pub(in crate::ts) fn write_pattern(&mut self, target: &AssignmentTarget<'_>) {
        PatternNames(self).visit_assignment_target(target);
    }
}
