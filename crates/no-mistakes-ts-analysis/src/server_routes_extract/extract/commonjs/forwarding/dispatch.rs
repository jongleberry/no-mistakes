use super::{Calls, Origin, Step};
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectPropertyKind};

impl<'a> Calls<'a> {
    pub(super) fn dispatch(&mut self, call: &'a CallExpression<'a>) {
        let mut target = &call.callee;
        if let Some(member) = target.get_inner_expression().as_member_expression() {
            let property = no_mistakes_ts_facts::ast::member_property_name(member);
            if matches!(property.as_deref(), Some("call" | "apply" | "bind")) {
                target = member.object();
            }
        }
        let origin = self.origin(target);
        if self.forwards_request(&call.arguments) {
            self.follow(origin);
        } else {
            self.capture(origin);
        }
        for arg in &call.arguments {
            if let Some(expr) = arg.as_expression() {
                self.capture(self.origin(expr));
            }
        }
    }

    fn capture(&mut self, origin: Origin<'a>) {
        if let Origin::Targets(targets) = origin {
            self.pending.extend(
                targets
                    .helpers
                    .into_values()
                    .map(|helper| Step::Enter(helper, false)),
            );
        }
    }

    pub(super) fn forwards_request(&self, args: &'a [Argument<'a>]) -> bool {
        args.iter().any(|arg| {
            arg.as_expression()
                .is_none_or(|expr| self.may_forward(expr))
        })
    }

    // A spread, a write or even one unknown helper argument can carry the
    // request. Only discard values that cannot be a handler argument.
    pub(super) fn may_forward(&self, expr: &'a Expression<'a>) -> bool {
        match expr.get_inner_expression() {
            Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::FunctionExpression(_)
            | Expression::ArrowFunctionExpression(_) => false,
            Expression::ObjectExpression(object) => {
                object.properties.iter().any(|entry| match entry {
                    ObjectPropertyKind::ObjectProperty(property) => {
                        self.may_forward(&property.value)
                    }
                    _ => true,
                })
            }
            Expression::ArrayExpression(array) => array.elements.iter().any(|item| {
                item.as_expression()
                    .is_none_or(|expr| self.may_forward(expr))
            }),
            Expression::StaticMemberExpression(member)
                if matches!(self.origin(&member.object), Origin::Request) =>
            {
                !matches!(
                    member.property.name.as_str(),
                    "url" | "method" | "user" | "path"
                )
            }
            _ => true,
        }
    }
}
