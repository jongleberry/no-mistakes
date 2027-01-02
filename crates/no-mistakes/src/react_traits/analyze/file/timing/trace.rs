use super::hooks::callback;
use super::Timing;
use oxc_ast::ast::Expression;
use oxc_span::Span;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(in super::super) enum When {
    Deferred,
    Unknown,
    Render,
}

impl Timing<'_> {
    fn owner(&self, span: Span) -> Option<Span> {
        self.functions
            .iter()
            .rev()
            .copied()
            .find(|f| f.contains_inclusive(span))
            .map(|body| self.fields.get(&body).copied().unwrap_or(body))
    }

    /// Track the actual callback arguments separately for each helper invocation.
    /// A deferred path explains a use but cannot override an eager or uncertain one.
    pub(in super::super) fn when(&self, component: Span, fetch: Span) -> When {
        use When::{Deferred, Render};
        let Some(target) = self.owner(fetch) else {
            return if component.contains_inclusive(fetch) {
                Render
            } else {
                Deferred
            };
        };
        self.trace(component, Some(target))
    }

    pub(in super::super) fn missing_instance_call(&self, component: Span) -> bool {
        (!self.instances.sites.is_empty() || !self.instances.classes.is_empty())
            && self.trace(component, None) == When::Unknown
    }

    fn trace(&self, component: Span, target: Option<Span>) -> When {
        use When::{Deferred, Render, Unknown};
        let root = if self.instances.classes.contains_key(&component) {
            component
        } else if let Some(root) = self
            .functions
            .iter()
            .find(|f| component.contains_inclusive(**f))
        {
            *root
        } else {
            return if target.is_some_and(|span| component.contains_inclusive(span)) {
                Unknown
            } else {
                Deferred
            };
        };
        let mut pending = super::reach::Pending::default();
        pending.push((root, vec![], Render));
        let mut visited = HashSet::new();
        let mut reached = None;
        while let Some((owner, args, when)) = pending.pop() {
            if !visited.insert((owner, args.clone(), when)) {
                continue;
            }
            if self.instances.classes.contains_key(&owner) {
                self.expand(owner, args, when, true, &mut pending);
                continue;
            }
            if Some(owner) == target {
                if when == Render {
                    return Render;
                }
                reached = Some(when.max(reached.unwrap_or(Deferred)));
            }
            if let Some(members) = self.members.get(&owner) {
                let scope = self.owner(owner).unwrap_or(owner);
                for member in members.values() {
                    self.enqueue(member, scope, &args, when.min(Unknown), &mut pending);
                }
                continue;
            }
            self.construct(owner, &args, when, &mut pending);
            for tag in self.tags.get(&owner).into_iter().flatten() {
                self.jsx(tag, owner, &args, when, &mut pending);
            }
            for (uses, timing) in [
                (&self.executors, when),
                (&self.unknown, when.min(Unknown)),
                (&self.later, Deferred),
                (&self.returns, Deferred),
            ] {
                for expr in uses.get(&owner).into_iter().flatten() {
                    self.enqueue(expr, owner, &args, timing, &mut pending);
                }
            }
            for call in self.calls.get(&owner).into_iter().flatten() {
                let callee = call.callee.get_inner_expression();
                let mut captured = args.clone();
                if let Some(local) = self
                    .resolve(callee, owner, &mut captured)
                    .filter(|s| self.params.contains_key(s))
                {
                    // The file visitor already resolves direct module calls with
                    // semantic scope, defaults, generator and mutation checks.
                    if target.is_some_and(|span| !component.contains_inclusive(span))
                        && self.parents[&owner].is_none()
                        && component.contains_inclusive(owner)
                        && matches!(callee, Expression::Identifier(id) if self.bindings.get(&(None,id.name.as_str()))==Some(&local))
                    {
                        continue;
                    }
                    let values = call
                        .arguments
                        .iter()
                        .enumerate()
                        .map(|(i, arg)| {
                            let expr = arg.as_expression()?;
                            if !matches!(self.params[&local].get(i), Some(Some(_))) {
                                self.enqueue(expr, owner, &args, when.min(Unknown), &mut pending);
                            }
                            self.argument_value(expr, owner, &mut captured)
                        })
                        .collect();
                    let bound = self.arguments(local, call, &captured, values, 0);
                    if let Some(previous) = self.ambiguous.get(&local) {
                        for old in previous {
                            pending.push((*old, bound.clone(), when.min(Unknown)));
                        }
                        pending.push((local, bound, when.min(Unknown)));
                    } else {
                        pending.push((local, bound, when));
                    }
                    continue;
                }
                if when != Deferred {
                    if target.is_none() && self.missing_dispatch(callee, owner, &mut captured) {
                        return Unknown;
                    }
                    self.lost(callee, owner, &args, &mut pending);
                }
                let promise = matches!(callee, Expression::StaticMemberExpression(m)
                    if self.promise(&m.object, owner));
                let array = callee.as_member_expression().is_some_and(|m| {
                    self.resolve(m.object(), owner, &mut args.clone())
                        .is_some_and(|v| self.arrays.contains(&v))
                });
                for (i, arg) in call.arguments.iter().enumerate() {
                    let timing = when.min(callback(
                        callee,
                        i,
                        self.events.contains(&call.span),
                        promise,
                        array,
                    ));
                    if let Some(expr) = arg.as_expression() {
                        self.enqueue(expr, owner, &args, timing, &mut pending);
                    }
                }
            }
        }
        let Some(target) = target else {
            return Deferred;
        };
        // A proven render already returned above. An unfinished search cannot
        // establish that the remaining fetch is deferred or unreachable.
        if pending.incomplete {
            return Unknown;
        }
        reached.unwrap_or_else(|| {
            // Reached class values already propagated their timing to both methods.
            let nested = self
                .renders
                .values()
                .any(|methods| methods.contains(&target));
            if !component.contains_inclusive(target)
                || self.inactive(target)
                || nested
                || self
                    .enclosing_class(target)
                    .is_some_and(|class| self.inactive(class))
            {
                Deferred
            } else {
                Unknown
            }
        })
    }
}
