use super::{
    matches_key, ClassElement, Expression, MethodDefinitionKind, ObjectMethodKind,
    ObjectPropertyKind, References,
};

impl<'ast> References<'_, '_, 'ast> {
    pub(in crate::test_flow::containers) fn check_write(
        &mut self,
        target: &oxc_ast::ast::SimpleAssignmentTarget<'ast>,
    ) {
        if self.execution.deferred() {
            return;
        }
        if let Some(member) = target.as_member_expression() {
            self.setter(
                member.object(),
                member.static_property_name().and_then(|name| name.as_str()),
            );
        }
    }

    pub(in crate::test_flow::containers) fn setter(
        &mut self,
        receiver: &Expression<'ast>,
        key: Option<&str>,
    ) {
        match receiver.get_inner_expression() {
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    if let ObjectPropertyKind::MethodProperty(method) = property {
                        if method.kind == ObjectMethodKind::Set && matches_key(&method.key, key) {
                            self.method_target(&method.value);
                        }
                    }
                }
            }
            Expression::ClassExpression(class) => {
                for item in &class.body.body {
                    if let ClassElement::MethodDefinition(method) = item {
                        if method.r#static
                            && method.kind == MethodDefinitionKind::Set
                            && matches_key(&method.key, key)
                        {
                            self.method_target(&method.value);
                        }
                    }
                }
            }
            _ => self.record_target(receiver),
        }
    }
}
