//! Keep the arguments captured by a closure as it crosses another call.
use super::Timing;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::{GetSpan, Span};

pub(super) type Arguments = Vec<(Span, Vec<Option<Span>>)>;

impl Timing<'_> {
    pub(super) fn arguments(
        &self,
        local: Span,
        call: &CallExpression<'_>,
        outer: &Arguments,
        mut values: Vec<Option<Span>>,
        depth: usize,
    ) -> Arguments {
        let mut args = outer.clone();
        args.retain(|(scope, _)| *scope != local);
        values.resize(self.params[&local].len(), None);
        for (i, value) in values.iter_mut().enumerate() {
            if call
                .arguments
                .get(i)
                .is_none_or(|arg| arg.as_expression().is_some_and(Expression::is_undefined))
            {
                if let Some(default) = self.defaults.get(&(local, i)) {
                    // Retain an unresolved default until the parameter is consumed.
                    let resolved = self.value(default, local, &mut args, depth + 1);
                    *value = resolved.or(Some(default.span()));
                }
            }
        }
        if !values.is_empty() {
            args.push((local, values));
        }
        args
    }

    pub(super) fn resolve(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &mut Arguments,
    ) -> Option<Span> {
        self.value(expr, owner, args, 0)
    }

    // Keep an unread argument's source until a helper actually consumes it.
    pub(super) fn argument_value(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &mut Arguments,
    ) -> Option<Span> {
        self.resolve(expr, owner, args).or_else(|| {
            let span = expr.span();
            self.argument_sources.contains_key(&span).then_some(span)
        })
    }

    pub(super) fn lookup(
        &self,
        name: &str,
        site: Span,
        owner: Span,
        args: &mut Arguments,
        depth: usize,
    ) -> Option<Span> {
        let value = self.binding(name, site, owner, args)?;
        // A useRef call is itself a resolved object with a known current member.
        if self.argument_sources.contains_key(&value) && !self.members.contains_key(&value) {
            return None;
        }
        // Only preserve a shared fact across writes. Arrays all iterate eagerly,
        // and direct functions have their own call traversal in trace.
        if self.ambiguous.contains_key(&value) {
            let mut writes = std::iter::successors(Some(value), |span| {
                self.ambiguous.get(span)?.first().copied()
            });
            if !writes.clone().all(|v| self.arrays.contains(&v))
                && !writes.all(|v| self.params.contains_key(&v))
            {
                return None;
            }
        }
        match self.initializers.get(&value) {
            Some(expr) => self.value(expr, owner, args, depth + 1),
            None => Some(value),
        }
    }

    pub(super) fn binding(
        &self,
        name: &str,
        site: Span,
        owner: Span,
        args: &Arguments,
    ) -> Option<Span> {
        let mut scope = self.parents.contains_key(&owner).then_some(owner);
        if let Some((_, _, value)) = self
            .locals
            .iter()
            .rev()
            .find(|(block, key, _)| *key == name && block.contains_inclusive(site))
        {
            return Some(*value);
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
                        .find(|(key, _)| *key == span)?
                        .1
                        .get(i)
                        .copied()
                        .flatten();
                }
            }
            if let Some(value) = self.bindings.get(&(scope, name)) {
                return Some(*value);
            }
            scope = *self.parents.get(&scope?)?;
        }
    }

    pub(super) fn value(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &mut Arguments,
        depth: usize,
    ) -> Option<Span> {
        // Initializers can point back to themselves.
        if depth >= 32 {
            return None;
        }
        let expr = expr.get_inner_expression();
        match expr {
            Expression::Identifier(id) => {
                self.lookup(id.name.as_str(), id.span, owner, args, depth)
            }
            Expression::NewExpression(new) => Some(new.span),
            Expression::StaticMemberExpression(member) => self.instance_member(
                &member.object,
                member.property.name.as_str(),
                owner,
                args,
                depth,
            ),
            Expression::CallExpression(call) => {
                if crate::react_traits::analyze::components::react_callee_name(&call.callee)
                    == Some("useCallback")
                {
                    return self.value(
                        call.arguments.first()?.as_expression()?,
                        owner,
                        args,
                        depth + 1,
                    );
                }
                if self.members.contains_key(&call.span) {
                    return Some(call.span);
                }
                let init = self.initializer(call);
                let factory = self.value(init.unwrap_or(&call.callee), owner, args, depth + 1)?;
                let [value] = self.returns.get(&factory)?.as_slice() else {
                    return None;
                };
                if init.is_some() {
                    return self.value(value, factory, args, depth + 1);
                }
                let values = call
                    .arguments
                    .iter()
                    .map(|a| {
                        a.as_expression()
                            .and_then(|e| self.value(e, owner, args, depth + 1))
                    })
                    .collect();
                *args = self.arguments(factory, call, args, values, depth);
                self.value(value, factory, args, depth + 1)
            }
            Expression::ArrowFunctionExpression(_)
            | Expression::ClassExpression(_)
            | Expression::FunctionExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::ObjectExpression(_) => Some(expr.span()),
            _ => None,
        }
    }
}
