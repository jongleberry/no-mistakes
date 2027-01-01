use super::Timing;
use crate::react_traits::analyze::components::react_callee_name;
use oxc_ast::ast::Expression;
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in super::super) enum When {
    Deferred,
    Unknown,
    Render,
}

fn callback(callee: &Expression<'_>, index: usize) -> When {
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
            Some(
                "then" | "catch" | "finally" | "handleSubmit" | "addEventListener" | "setTimeout"
                | "setInterval",
            ) => Deferred,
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

    fn resolve(&self, expr: &Expression<'_>, owner: Span, args: &[Option<Span>]) -> Option<Span> {
        match expr.get_inner_expression() {
            Expression::Identifier(id) => {
                let mut name = id.name.as_str();
                let mut scope = Some(owner);
                // Each step leaves a function or follows an alias. Bound alias cycles.
                for _ in 0..=self.parents.len() + self.aliases.len() {
                    if let Some(span) = scope {
                        if let Some(i) = self.params[&span].iter().position(|p| *p == Some(name)) {
                            return (span == owner)
                                .then(|| args.get(i).copied().flatten())
                                .flatten();
                        }
                    }
                    if let Some(value) = self.bindings.get(&(scope, name)) {
                        match self.aliases.get(value) {
                            Some(alias) => name = alias,
                            None => return Some(*value),
                        }
                    } else {
                        scope = self.parents[&scope?];
                    }
                }
                None
            }
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                Some(expr.get_inner_expression().span())
            }
            _ => None,
        }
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
        if self
            .renders
            .iter()
            .any(|r| component.contains_inclusive(*r))
            && !self.renders.contains(&root)
        {
            return Deferred;
        }
        if root == target {
            return Render;
        }
        let mut pending = vec![(root, Vec::new(), Render)];
        let mut visited = HashSet::new();
        let mut reached = Deferred;
        while let Some((owner, args, when)) = pending.pop() {
            if !visited.insert((owner, args.clone(), when == Render)) {
                continue;
            }
            if owner == target {
                if when == Render {
                    return Render;
                }
                reached = Unknown;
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
                    pending.push((local, values, when));
                    continue;
                }
                for (i, value) in values.into_iter().enumerate() {
                    let timing = when.min(callback(callee, i));
                    if let Some(span) = value.filter(|_| timing != Deferred) {
                        pending.push((span, Vec::new(), timing));
                    }
                }
            }
        }
        reached
    }
}
