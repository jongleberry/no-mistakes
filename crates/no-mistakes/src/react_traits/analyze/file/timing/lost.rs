//! Recover possible targets at a use without treating an uncertain write
//! as definite. Keep the selected path so sibling properties stay inactive.
use super::{reach::Pending, resolve::Arguments, Timing, When};
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::{GetSpan, Span};

impl Timing<'_> {
    pub(super) fn lost(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &Arguments,
        pending: &mut Pending,
    ) {
        let mut choices = vec![(expr, owner, Vec::new(), args.clone())];
        let mut seen = crate::fx::fx_set();
        while let Some((expr, owner, mut path, args)) = choices.pop() {
            let expr = expr.get_inner_expression();
            if !seen.insert((expr.span(), owner)) {
                continue;
            }
            for old in self.ambiguous.get(&expr.span()).into_iter().flatten() {
                if let Some(init) = self.initializers.get(old) {
                    choices.push((init, owner, path.clone(), args.clone()));
                }
            }
            let mut captured = args.clone();
            if let Some(span) = self.resolve(expr, owner, &mut captured) {
                self.follow_candidate(span, captured, &path, pending);
                continue;
            }
            if let Some(member) = expr.as_member_expression() {
                path.push(member.static_property_name().and_then(|key| key.as_str()));
                choices.push((member.object(), owner, path, args));
                continue;
            }
            match expr {
                Expression::Identifier(id) => {
                    if let Some(span) = self.binding(id.name.as_str(), id.span, owner, &args) {
                        if let Some(&(caller, arg)) = self.argument_sources.get(&span) {
                            choices.push((arg, caller, path, args));
                        } else if let Some(init) = self.initializers.get(&span) {
                            choices.push((init, owner, path, args));
                        }
                    }
                }
                Expression::ConditionalExpression(choice) => {
                    choices.push((&choice.consequent, owner, path.clone(), args.clone()));
                    choices.push((&choice.alternate, owner, path, args));
                }
                Expression::LogicalExpression(choice) => {
                    choices.push((&choice.left, owner, path.clone(), args.clone()));
                    choices.push((&choice.right, owner, path, args));
                }
                Expression::CallExpression(call) => {
                    if let Some((factory, bound)) = self.factory_scope(call, owner, args) {
                        for result in &self.returns[&factory] {
                            choices.push((result, factory, path.clone(), bound.clone()));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn factory_scope(
        &self,
        call: &CallExpression<'_>,
        owner: Span,
        mut captured: Arguments,
    ) -> Option<(Span, Arguments)> {
        let init = self.initializer(call);
        let factory = self.resolve(init.unwrap_or(&call.callee), owner, &mut captured)?;
        self.returns.get(&factory)?;
        if init.is_none() {
            let values = call
                .arguments
                .iter()
                .map(|a| {
                    a.as_expression()
                        .and_then(|e| self.argument_value(e, owner, &mut captured))
                })
                .collect();
            captured = self.arguments(factory, call, &captured, values, 0);
        }
        Some((factory, captured))
    }

    fn follow_candidate(
        &self,
        mut span: Span,
        mut captured: Arguments,
        path: &[Option<&str>],
        pending: &mut Pending,
    ) {
        for key in path.iter().rev() {
            // Calling another method on an instance does not itself render it.
            if let Some(class) = self.instance_class(span, &mut captured, 0) {
                let Some(name) = key else { break };
                let Some(method) = self.class_member(class, name, &mut captured, 0) else {
                    return;
                };
                span = method;
                continue;
            }
            let Some(member) = key.and_then(|name| self.members.get(&span)?.get(name)) else {
                break;
            };
            let Some(value) = self.resolve(member, span, &mut captured) else {
                break;
            };
            span = value;
        }
        let target = self.instance_class(span, &mut captured, 0).unwrap_or(span);
        pending.push((target, captured, When::Unknown));
    }
}
