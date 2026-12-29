use super::{object_identifier, CallExpression, Expression, Framework, ServerRouteVisitor};
impl ServerRouteVisitor<'_> {
    pub(super) fn record_chain(
        &mut self,
        call: &CallExpression<'_>,
        object: &Expression<'_>,
        method: &str,
    ) -> bool {
        let Expression::CallExpression(chain) = object else {
            return false;
        };
        let binding = match &chain.callee {
            Expression::Identifier(id)
                if self.framework_for(id.name.as_str()) == Framework::KoaPathMatch =>
            {
                id.name.to_string()
            }
            Expression::StaticMemberExpression(member) => {
                if !matches!(member.property.name.as_str(), "route" | "basePath") {
                    return self.record_chain(call, &member.object, method);
                }
                let Some(binding) = object_identifier(&member.object) else {
                    return false;
                };
                binding
            }
            _ => return false,
        };
        let Some(arg) = chain.arguments.first() else {
            return false;
        };
        if let Some(path) = self.literal_arg(arg) {
            self.push_route(call, &binding, method, &path);
        } else if self.framework_for(&binding) == Framework::Express {
            self.record_express_paths(call, &binding, method, self.express_paths(Some(arg)));
        }
        true
    }
}
