//! Keep the arguments captured by a closure as it crosses another call.
use super::{choices::BoundArg, Timing};
use oxc_ast::ast::{Argument, Expression};
use oxc_span::{GetSpan, Span};

pub(super) type Arguments = Vec<(Span, Vec<BoundArg>)>;
pub(super) const MODULE_OWNER: Span = Span::new(u32::MAX, u32::MAX);

impl Timing<'_> {
    pub(super) fn arguments(
        &self,
        local: Span,
        call_args: &[Argument<'_>],
        outer: &Arguments,
        mut values: Vec<BoundArg>,
        depth: usize,
    ) -> Arguments {
        let mut args = outer.clone();
        args.retain(|(scope, _)| *scope != local);
        let param_count = self.params[&local].len();
        let spread = call_args.iter().position(Argument::is_spread);
        if let Some(index) = spread {
            values.truncate(index);
            values.resize(param_count, BoundArg::Spread);
        } else {
            values.resize(param_count, BoundArg::Missing);
        }
        let limit = spread.unwrap_or(param_count).min(param_count);
        for (i, value) in values[..limit].iter_mut().enumerate() {
            if call_args
                .get(i)
                .is_none_or(|arg| arg.as_expression().is_some_and(Expression::is_undefined))
            {
                if let Some(default) = self.defaults.get(&(local, i)) {
                    // Retain an unresolved default until the parameter is consumed.
                    let resolved = self.value(default, local, &mut args, depth + 1);
                    *value = BoundArg::Known(resolved.unwrap_or(default.span()));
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

    pub(super) fn lookup(
        &self,
        name: &str,
        site: Span,
        owner: Span,
        args: &mut Arguments,
        depth: usize,
    ) -> Option<Span> {
        let value = self.binding(name, site, owner, args)?;
        if self.argument_sources.contains_key(&value)
            && !self.members.contains_key(&value)
            && !self.initializers.contains_key(&value)
        {
            return None;
        }
        // Only preserve a shared fact across array writes (all iterate eagerly).
        if self.ambiguous.contains_key(&value) {
            let mut writes = std::iter::successors(Some(value), |span| {
                self.ambiguous.get(span)?.first().copied()
            });
            if !writes.all(|v| self.arrays.contains(&v)) {
                return None;
            }
        }
        match self.initializers.get(&value) {
            Some(&(scope, expr)) => {
                self.value(expr, scope.unwrap_or(MODULE_OWNER), args, depth + 1)
            }
            None => Some(value),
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
                let limit = call
                    .arguments
                    .iter()
                    .position(Argument::is_spread)
                    .unwrap_or(call.arguments.len());
                let values = call.arguments[..limit]
                    .iter()
                    .map(|a| {
                        a.as_expression().map_or(BoundArg::Missing, |e| {
                            self.value(e, owner, args, depth + 1)
                                .map(BoundArg::Known)
                                .unwrap_or_else(|| self.spread_or_missing(e, owner, args))
                        })
                    })
                    .collect();
                *args = self.arguments(factory, &call.arguments, args, values, depth);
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
