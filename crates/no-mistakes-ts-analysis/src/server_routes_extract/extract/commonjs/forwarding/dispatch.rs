use super::{Calls, Flow, Origin};
use oxc_ast::ast::{Argument, Expression, TaggedTemplateExpression};

impl<'a> Calls<'a> {
    pub(super) fn invoke(&mut self, mut target: &'a Expression<'a>, args: &'a [Argument<'a>]) {
        let mut apply = false;
        let mut args = args;
        if let Some(member) = target.get_inner_expression().as_member_expression() {
            let property = no_mistakes_ts_facts::ast::member_property_name(member);
            if matches!(property.as_deref(), Some("call" | "apply" | "bind")) {
                target = member.object();
                args = args.get(1..).unwrap_or_default();
                apply = property.as_deref() == Some("apply");
            }
        }
        let mut values = Vec::new();
        let mut bound = &[][..];
        if let Expression::CallExpression(call) = target.get_inner_expression() {
            if let Expression::StaticMemberExpression(member) = &call.callee {
                if member.property.name == "bind" {
                    target = &member.object;
                    bound = call.arguments.get(1..).unwrap_or_default();
                }
            }
        }
        for arg in bound.iter().chain(args) {
            let (expr, spread) = match arg {
                Argument::SpreadElement(spread) => (&spread.argument, true),
                _ => {
                    let Some(expr) = arg.as_expression() else {
                        continue;
                    };
                    // A named callback can close over the original pair.
                    if matches!(expr.get_inner_expression(), Expression::Identifier(_)) {
                        self.capture(self.origin(expr));
                    }
                    (expr, apply)
                }
            };
            if spread {
                if let Origin::Arguments(arguments) = self.origin(expr) {
                    values.extend(arguments);
                    continue;
                }
            }
            let flow = self.flow(expr);
            if spread && flow == Flow::Pair {
                values.extend([Flow::Request, Flow::Response]);
            } else {
                values.push(flow);
            }
        }
        self.dispatch(target, values);
    }

    pub(super) fn tagged(&mut self, tag: &'a TaggedTemplateExpression<'a>) {
        let mut values = vec![Flow::None]; // Template strings precede the substitutions.
        values.extend(tag.quasi.expressions.iter().map(|expr| self.flow(expr)));
        self.dispatch(&tag.tag, values);
    }

    fn dispatch(&mut self, target: &'a Expression<'a>, values: Vec<Flow>) {
        if let Some(member) = target.get_inner_expression().as_member_expression() {
            let object = member.object().get_inner_expression();
            if matches!(
                self.origin(object),
                Origin::Value(Flow::Request | Flow::Response)
            ) || matches!(object, Expression::Identifier(id) if id.name == "console" && self.lookup("console").is_none())
            {
                return;
            }
        }
        let origin = self.origin(target);
        if origin.flow() != Flow::Next {
            self.follow(origin, Some(values));
        }
    }

    fn capture(&mut self, origin: Origin<'a>) {
        if let Origin::Targets(targets) = origin {
            self.pending.extend(
                targets
                    .helpers
                    .into_values()
                    .map(|helper| super::Step::Enter(helper, Vec::new())),
            );
        }
    }
}
