use super::{Calls, Origin, Step};
use oxc_ast::ast::{Argument, ArrayExpressionElement, CallExpression, Expression};

impl<'a> Calls<'a> {
    pub(super) fn dispatch(&mut self, call: &'a CallExpression<'a>) {
        let mut args = call.arguments.as_slice();
        let mut target = &call.callee;
        let mut apply = false;
        if let Some(member) = target.get_inner_expression().as_member_expression() {
            let property = no_mistakes_ts_facts::ast::member_property_name(member);
            if matches!(property.as_deref(), Some("call" | "apply" | "bind")) {
                target = member.object();
                args = args.get(1..).unwrap_or_default();
                apply = property.as_deref() == Some("apply");
            }
        }
        let origin = self.origin(target);
        if self.forwards_request(args, apply) {
            self.follow(origin);
        } else if let Origin::Local(helper) = origin {
            self.pending.push(Step::Enter(helper, false));
        }
        // A callback can capture the outer request even if the caller never
        // receives it. Its own parameters belong to the callback API.
        for arg in &call.arguments {
            if let Some(expr) = arg.as_expression() {
                if let Origin::Local(helper) = self.origin(expr) {
                    self.pending.push(Step::Enter(helper, false));
                }
            }
        }
    }

    fn forwards_request(&self, args: &'a [Argument<'a>], apply: bool) -> bool {
        let pair = |first, second| {
            matches!(self.origin(first), Origin::Request)
                && matches!(self.origin(second), Origin::Response)
        };
        if apply {
            let Some(list) = args.first().and_then(Argument::as_expression) else {
                return false;
            };
            if let Expression::ArrayExpression(array) = list.get_inner_expression() {
                return matches!(array.elements.as_slice(), [first, second, ..]
                    if ArrayExpressionElement::as_expression(first)
                        .zip(second.as_expression()).is_some_and(|(a,b)| pair(a,b)));
            }
            return matches!(self.origin(list), Origin::Rest);
        }
        match args {
            [Argument::SpreadElement(spread), ..] => {
                matches!(self.origin(&spread.argument), Origin::Rest)
            }
            [first, second, ..] => first
                .as_expression()
                .zip(second.as_expression())
                .is_some_and(|(a, b)| pair(a, b)),
            _ => false,
        }
    }
}
