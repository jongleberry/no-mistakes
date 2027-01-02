//! Recover possible targets at a use without treating an uncertain write
//! as definite. Keep the selected path so sibling properties stay inactive.
use super::{reach::Pending, resolve::Arguments, Timing, When};
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::{GetSpan, Span};

// Two self-writes can double the number of distinct paths at each level.
// Count queued alternatives as well as visited ones, including factory returns.
const MAX_CHOICES: usize = 1024;

impl Timing<'_> {
    pub(super) fn binding_source(
        &self,
        span: Span,
        owner: Span,
    ) -> Option<(Span, &Expression<'_>)> {
        self.argument_sources
            .get(&span)
            .copied()
            .or_else(|| self.initializers.get(&span).map(|&init| (owner, init)))
    }

    pub(super) fn lost(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &Arguments,
        pending: &mut Pending,
    ) {
        self.lost_path(expr, owner, args, Vec::new(), pending);
    }

    pub(super) fn lost_path<'a>(
        &'a self,
        expr: &'a Expression<'a>,
        owner: Span,
        args: &Arguments,
        path: Vec<Option<&'a str>>,
        pending: &mut Pending,
    ) {
        if self
            .walk_choices(expr, owner, args, path, pending)
            .is_none()
        {
            pending.incomplete = true;
        }
    }

    fn walk_choices<'a>(
        &'a self,
        expr: &'a Expression<'a>,
        owner: Span,
        args: &Arguments,
        path: Vec<Option<&'a str>>,
        pending: &mut Pending,
    ) -> Option<()> {
        let mut choices = vec![(expr, owner, path, args.clone())];
        let mut remaining = MAX_CHOICES - 1;
        let mut seen = crate::fx::fx_set();
        while let Some((expr, owner, mut path, args)) = choices.pop() {
            let mut schedule = |choice| {
                remaining = remaining.checked_sub(1)?;
                choices.push(choice);
                Some(())
            };
            let expr = expr.get_inner_expression();
            // A self-write like h = h.next grows a different path each time.
            // Use the same depth bound as value resolution.
            if path.len() > 32 || !seen.insert((expr.span(), owner, path.clone(), args.clone())) {
                continue;
            }
            for old in self.ambiguous.get(&expr.span()).into_iter().flatten() {
                if let Some(init) = self.initializers.get(old) {
                    schedule((init, owner, path.clone(), args.clone()))?;
                }
            }
            let mut captured = args.clone();
            if let Some(span) = self.resolve(expr, owner, &mut captured) {
                self.follow_candidate(span, captured, &path, pending);
                continue;
            }
            if let Some(member) = expr.as_member_expression() {
                path.push(member.static_property_name().and_then(|key| key.as_str()));
                schedule((member.object(), owner, path, args))?;
                continue;
            }
            match expr {
                Expression::Identifier(id) => {
                    if let Some((scope, source)) = self
                        .binding(id.name.as_str(), id.span, owner, &args)
                        .and_then(|span| self.binding_source(span, owner))
                    {
                        schedule((source, scope, path, args))?;
                    }
                }
                Expression::ConditionalExpression(choice) => {
                    schedule((&choice.consequent, owner, path.clone(), args.clone()))?;
                    schedule((&choice.alternate, owner, path, args))?;
                }
                Expression::LogicalExpression(choice) => {
                    schedule((&choice.left, owner, path.clone(), args.clone()))?;
                    schedule((&choice.right, owner, path, args))?;
                }
                Expression::CallExpression(call) => {
                    if let Some((factory, bound)) = self.factory_scope(call, owner, args) {
                        for result in &self.returns[&factory] {
                            schedule((result, factory, path.clone(), bound.clone()))?;
                        }
                    }
                }
                _ => {}
            }
        }
        Some(())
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
