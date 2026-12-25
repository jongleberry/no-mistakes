use super::{Addition, Collector};
use crate::ts_queues::usage::root_binding::root_binding;
use oxc_ast::ast::{Argument, Expression};
use oxc_span::{GetSpan, Span};

impl Collector<'_> {
    /// A call reads the member whose method it runs: `email` in
    /// `registry.email.send()`. `registry.run()` does not show what else of
    /// `registry` it reads.
    pub(super) fn called(&mut self, callee: &Expression) {
        let Some(member) = callee.get_inner_expression().as_member_expression() else {
            return;
        };
        let object = member.object().get_inner_expression();
        let owner = match object {
            Expression::Identifier(identifier) => Some((&**identifier, Vec::new())),
            // A call in the chain hides the path. The read below it says more.
            _ => root_binding(object).filter(|(_, path)| !path.is_empty()),
        };
        if let Some((root, path)) = owner {
            self.read_members.entry(root.span.start).or_insert(path);
        }
    }

    /// What a call is given can stay in the binding whose method it is, and in
    /// every binding it is passed, together with what the callee itself uses.
    pub(super) fn call(&mut self, callee: &Expression, arguments: &[Argument]) {
        let Some((first, last)) = arguments.first().zip(arguments.last()) else {
            return;
        };
        let given = Span::new(first.span().start, last.span().end);
        let method_of = root_binding(callee).and_then(|(root, _)| self.symbol(root));
        if let Some(root) = method_of {
            self.add(root, Addition::of(given));
        }
        for argument in arguments {
            let expression = match argument {
                Argument::SpreadElement(spread) => Some(&spread.argument),
                argument => argument.as_expression(),
            };
            let binding = expression.and_then(|passed| match passed.get_inner_expression() {
                Expression::Identifier(identifier) => Some((&**identifier, Vec::new(), false)),
                // A member is a part of its binding, as `registry.jobs` is.
                member => root_binding(member).map(|(root, path)| (root, path, true)),
            });
            let Some((binding, member, of_member)) = binding else {
                continue;
            };
            if let Some(passed) = self.symbol(binding) {
                for (span, method_of) in [(given, None), (callee.span(), method_of)] {
                    let member = member.clone();
                    let addition = Addition {
                        span,
                        method_of,
                        member,
                        of_member,
                    };
                    self.add(passed, addition);
                }
            }
        }
    }
}
