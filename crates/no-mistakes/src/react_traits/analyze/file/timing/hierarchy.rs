//! Construction visits every base. Rendering dispatches once, after construction.
use super::{reach::Pending, resolve::Arguments, Timing, When};
use oxc_ast::ast::Expression;
use oxc_span::{GetSpan, Span};

impl Timing<'_> {
    pub(super) fn expand(
        &self,
        mut class: Span,
        mut args: Arguments,
        when: When,
        render: bool,
        pending: &mut Pending,
    ) {
        if render {
            let mut captured = args.clone();
            if let Some(method) = self.class_member(class, "render", &mut captured, 0) {
                pending.push((method, captured, when));
            }
        }
        let mut seen = crate::fx::fx_set();
        while seen.insert(class) {
            for &entry in self.constructors.get(&class).into_iter().flatten() {
                pending.push((entry, args.clone(), when));
            }
            let Some(base) = self
                .instances
                .classes
                .get(&class)
                .and_then(|c| c.heritage.as_ref())
            else {
                break;
            };
            let Some(parent) = self.base(class, &mut args, 0) else {
                if when != When::Deferred {
                    self.lost(&base.expression, class, &args, pending);
                }
                break;
            };
            class = parent;
        }
    }

    // An unresolved join may select a class, a constructed instance, or a
    // callback. Visit the leaves without assuming a particular branch ran.
    pub(super) fn alternatives(
        &self,
        value: &Expression<'_>,
        owner: Span,
        args: &Arguments,
        pending: &mut Pending,
    ) {
        let mut choices = vec![value];
        while let Some(choice) = choices.pop() {
            if let Some(previous) = self.ambiguous.get(&choice.span()) {
                choices.extend(
                    previous
                        .iter()
                        .filter_map(|span| self.initializers.get(span).copied()),
                );
            }
            match choice.get_inner_expression() {
                Expression::ConditionalExpression(expr) => {
                    choices.extend([&expr.consequent, &expr.alternate]);
                }
                Expression::LogicalExpression(expr) => choices.extend([&expr.left, &expr.right]),
                _ => {
                    let mut captured = args.clone();
                    if let Some(span) = self.resolve(choice, owner, &mut captured) {
                        let target = self.instance_class(span, &mut captured, 0).unwrap_or(span);
                        pending.push((target, captured, When::Unknown));
                    }
                }
            }
        }
    }
}
