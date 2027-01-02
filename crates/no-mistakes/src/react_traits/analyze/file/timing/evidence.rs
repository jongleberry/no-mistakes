use super::{choices::BoundArg, resolve::Arguments, Timing};
use oxc_ast::ast::{Expression, FormalParameters};
use oxc_span::{GetSpan, Span};

impl<'a> Timing<'a> {
    pub(super) fn record_arg_source(&mut self, owner: Span, arg: &'a Expression<'a>) {
        // Keep the forms lost_path can follow in the caller's scope. A helper
        // may ignore or defer the value, so only follow it at the use site.
        let inner = arg.get_inner_expression();
        if inner.is_member_expression()
            || matches!(
                inner,
                Expression::Identifier(_)
                    | Expression::CallExpression(_)
                    | Expression::ConditionalExpression(_)
                    | Expression::LogicalExpression(_)
            )
        {
            self.argument_sources.insert(arg.span(), (owner, arg));
        }
    }

    pub(super) fn record_argument(&mut self, owner: Span, arg: &'a Expression<'a>) {
        self.record_arg_source(owner, arg);
        self.handled(arg);
    }

    pub(super) fn bind(&mut self, name: &'a str, value: &'a Expression<'a>) {
        let value = value.get_inner_expression();
        self.handled(value);
        self.initializers.insert(value.span(), (self.owner, value));
        // Writes in a nested block still update the nearest enclosing binding.
        let previous = if let Some((_, _, local)) =
            self.locals.iter_mut().rev().find(|(block, key, _)| {
                *key == name
                    && block.contains_inclusive(value.span())
                    && self
                        .owner
                        .is_some_and(|owner| owner.contains_inclusive(*block))
            }) {
            Some(std::mem::replace(local, value.span()))
        } else {
            self.bindings.insert((self.owner, name), value.span())
        };
        if let Some(old) = previous {
            self.ambiguous.entry(value.span()).or_default().push(old);
        }
    }

    pub(super) fn enter(&mut self, span: Span, params: &'a FormalParameters<'a>) -> Option<Span> {
        for (i, param) in params.items.iter().enumerate() {
            if let Some(init) = param.initializer.as_deref() {
                self.handled(init);
                self.defaults.insert((span, i), init);
                self.initializers.insert(init.span(), (Some(span), init));
            }
        }
        self.functions.push(span);
        self.parents.insert(span, self.owner);
        self.params.insert(
            span,
            params
                .items
                .iter()
                .map(|p| {
                    p.pattern
                        .get_binding_identifier()
                        .map(|id| id.name.as_str())
                })
                .collect(),
        );
        self.owner.replace(span)
    }
    pub(super) fn defer(&mut self, value: &'a Expression<'a>) {
        self.handled(value);
        if let Some(owner) = self.owner {
            self.later.entry(owner).or_default().push(value);
        }
    }

    // Declarations without a consumer are inert. Check block bindings within
    // their lexical extent so an outer use cannot activate a shadow.
    pub(super) fn inactive(&self, target: Span) -> bool {
        let unused = |scope: Span, name: &str| {
            !self
                .references
                .get(name)
                .into_iter()
                .flatten()
                .any(|site| scope.contains_inclusive(*site))
        };
        self.locals
            .iter()
            .any(|(block, name, value)| *value == target && unused(*block, name))
            || self.bindings.iter().any(|((scope, name), value)| {
                *value == target && scope.is_some_and(|s| unused(s, name))
            })
            || self
                .methods
                .iter()
                .any(|(_, key, method)| *method == target && key == "componentDidMount")
            || self.members.values().any(|members| {
                members.iter().any(|(name, value)| {
                    value.get_inner_expression().span() == target
                        && !self.references.contains_key(name.as_str())
                })
            })
    }

    pub(super) fn binding_arg(
        &self,
        name: &str,
        site: Span,
        owner: Span,
        args: &Arguments,
    ) -> BoundArg {
        let mut scope = self.parents.contains_key(&owner).then_some(owner);
        if let Some((_, _, value)) = self
            .locals
            .iter()
            .rev()
            .find(|(block, key, _)| *key == name && block.contains_inclusive(site))
        {
            return BoundArg::Known(*value);
        }
        loop {
            if let Some(span) = scope {
                if let Some(i) = self
                    .params
                    .get(&span)
                    .into_iter()
                    .flatten()
                    .position(|p| *p == Some(name))
                {
                    return args
                        .iter()
                        .find(|(key, _)| *key == span)
                        .and_then(|(_, vals)| vals.get(i).copied())
                        .unwrap_or(BoundArg::Missing);
                }
            }
            if let Some(value) = self.bindings.get(&(scope, name)) {
                return BoundArg::Known(*value);
            }
            let Some(parent) = scope.and_then(|s| self.parents.get(&s)) else {
                return BoundArg::Missing;
            };
            scope = *parent;
        }
    }

    pub(super) fn binding(
        &self,
        name: &str,
        site: Span,
        owner: Span,
        args: &Arguments,
    ) -> Option<Span> {
        match self.binding_arg(name, site, owner, args) {
            BoundArg::Known(span) => Some(span),
            BoundArg::Spread | BoundArg::Missing => None,
        }
    }
}
