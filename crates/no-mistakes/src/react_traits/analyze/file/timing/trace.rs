use super::Timing;
use crate::react_traits::analyze::components::react_callee_name;
use oxc_ast::ast::Expression;
use oxc_span::Span;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in super::super) enum When {
    Deferred,
    Unknown,
    Render,
}

fn callback(callee: &Expression<'_>, index: usize, event: bool, promise: bool) -> When {
    use When::{Deferred, Render, Unknown};
    match react_callee_name(callee) {
        Some("useMemo" | "useState") if index == 0 => Render,
        Some(
            "useEffect"
            | "useLayoutEffect"
            | "useInsertionEffect"
            | "useCallback"
            | "setTimeout"
            | "setInterval"
            | "queueMicrotask"
            | "requestAnimationFrame",
        ) => Deferred,
        _ => match callee
            .as_member_expression()
            .and_then(|m| m.static_property_name())
            .and_then(|s| s.as_str())
        {
            Some(
                "map" | "filter" | "forEach" | "reduce" | "some" | "every" | "find" | "flatMap",
            ) if index == 0 => Render,
            Some("handleSubmit") if event => Deferred,
            Some("then" | "catch" | "finally") if promise => Deferred,
            Some("addEventListener" | "setTimeout" | "setInterval") => Deferred,
            _ => Unknown,
        },
    }
}

impl Timing<'_> {
    fn owner(&self, span: Span) -> Option<Span> {
        self.functions
            .iter()
            .rev()
            .copied()
            .find(|f| f.contains_inclusive(span))
    }

    /// Track the actual callback arguments separately for each helper invocation.
    /// A deferred caller never starts a traversal of its body.
    pub(in super::super) fn when(&self, component: Span, fetch: Span) -> When {
        use When::{Deferred, Render, Unknown};
        let Some(target) = self.owner(fetch) else {
            return Render;
        };
        let Some(root) = self
            .functions
            .iter()
            .copied()
            .find(|f| component.contains_inclusive(*f) && f.contains_inclusive(fetch))
        else {
            return Render;
        };
        let root = self
            .renders
            .iter()
            .find(|r| component.contains_inclusive(**r))
            .copied()
            .unwrap_or(root);
        if root == target {
            return Render;
        }
        let mut pending = vec![(root, super::resolve::Arguments::default(), Render)];
        let mut visited = HashSet::new();
        // All uses outside a known binding, return, event or call are queued
        // below as unknown. Only an unreachable body can finish without a use.
        let mut reached = None;
        while let Some((owner, args, when)) = pending.pop() {
            if !visited.insert((owner, args.clone(), when == Render)) {
                continue;
            }
            if let Some(members) = self.members.get(&owner) {
                for member in members.values() {
                    if let Some(value) = self.resolve(member, root, &args) {
                        pending.push((value, args.clone(), Unknown));
                    }
                }
                continue;
            }
            if owner == target {
                if when == Render {
                    return Render;
                }
                reached = Some(Unknown);
            }
            for (uses, timing) in [(&self.executors, when), (&self.unknown, Unknown)] {
                for expr in uses.get(&owner).into_iter().flatten() {
                    if let Some(value) = self.resolve(expr, owner, &args) {
                        pending.push((value, args.clone(), timing));
                    }
                }
            }
            for call in self.calls.get(&owner).into_iter().flatten() {
                let callee = call.callee.get_inner_expression();
                let values: Vec<_> = call
                    .arguments
                    .iter()
                    .map(|arg| {
                        arg.as_expression()
                            .and_then(|expr| self.resolve(expr, owner, &args))
                    })
                    .collect();
                if let Some(local) = self
                    .resolve(callee, owner, &args)
                    .filter(|s| self.params.contains_key(s))
                {
                    let bound = self.arguments(local, call, &args, values);
                    if let Some(previous) = self.ambiguous.get(&local) {
                        for old in previous {
                            pending.push((*old, bound.clone(), Unknown));
                        }
                        pending.push((local, bound, Unknown));
                    } else {
                        pending.push((local, bound, when));
                    }
                    continue;
                }
                let promise = matches!(callee, Expression::StaticMemberExpression(m)
                    if self.promise(&m.object, owner));
                for (i, value) in values.into_iter().enumerate() {
                    let timing = when.min(callback(
                        callee,
                        i,
                        self.events.contains(&call.span),
                        promise,
                    ));
                    if let Some(span) = value.filter(|_| timing != Deferred) {
                        pending.push((span, args.clone(), timing));
                    }
                }
            }
        }
        reached.unwrap_or(Deferred)
    }
}
