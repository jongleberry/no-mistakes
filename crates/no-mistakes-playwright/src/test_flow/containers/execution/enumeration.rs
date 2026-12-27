use super::{Expression, References};
use oxc_ast::ast::{ObjectMethodKind, ObjectPropertyKind};

impl<'ast> References<'_, '_, 'ast> {
    pub(in crate::test_flow::containers) fn own_getters(
        &mut self,
        properties: &[ObjectPropertyKind<'ast>],
    ) {
        for item in properties {
            if let ObjectPropertyKind::MethodProperty(method) = item {
                if method.kind == ObjectMethodKind::Get {
                    self.method_target(&method.value);
                }
            }
        }
    }
    // Copying enumerable properties reads getters but does not call stored methods.
    pub(super) fn read_spread(&mut self, value: &Expression<'ast>) {
        match value.get_inner_expression() {
            Expression::ConditionalExpression(choice) => {
                self.read_spread(&choice.consequent);
                self.read_spread(&choice.alternate);
            }
            Expression::LogicalExpression(choice) => {
                self.read_spread(&choice.left);
                self.read_spread(&choice.right);
            }
            Expression::SequenceExpression(seq) => {
                if let Some(last) = seq.expressions.last() {
                    self.read_spread(last);
                }
            }
            Expression::ObjectExpression(object) => self.own_getters(&object.properties),
            other => self.literal_member(other, None, false),
        }
    }
}
