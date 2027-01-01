use super::{object_identifier, CallExpression, Expression, Framework, ServerRouteVisitor};
impl ServerRouteVisitor<'_> {
    // Only follow methods that return the Express receiver. A one-argument
    // app.get or app.set reads a setting, so subsequent calls belong to the returned value.
    pub(in crate::server_routes_extract::extract) fn express_chain_owner(
        &self,
        mut object: &Expression<'_>,
    ) -> Option<String> {
        while let Expression::CallExpression(call) = object.get_inner_expression() {
            let member = call.callee.as_member_expression()?;
            let property = no_mistakes_ts_facts::ast::member_property_name(member)?;
            let name = property.as_ref();
            let registration = (super::VERBS.contains(&name)
                || matches!(name, "set" | "engine" | "param"))
                && call.arguments.len() >= 2;
            if !registration && !matches!(name, "use" | "disable" | "enable") {
                return None;
            }
            object = member.object();
        }
        let binding = object_identifier(object)?;
        (self.framework_for(&binding) == Framework::Express).then_some(binding)
    }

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
                let owner = match member.property.name.as_str() {
                    "route" => object_identifier(&member.object)
                        .or_else(|| self.express_chain_owner(&member.object)),
                    "basePath" => object_identifier(&member.object),
                    _ => return self.record_chain(call, &member.object, method),
                };
                let Some(binding) = owner else {
                    return false;
                };
                binding
            }
            _ => return false,
        };
        let Some(arg) = chain.arguments.first() else {
            return false;
        };
        if self.iteration_routes(call, &binding, method, arg) {
            return true;
        }
        if let Some(path) = self.literal_arg(arg) {
            self.push_route(call, &binding, method, &path);
        } else if self.framework_for(&binding) == Framework::Express {
            self.record_express_paths(call, &binding, method, self.express_paths(Some(arg)));
        }
        true
    }
}
