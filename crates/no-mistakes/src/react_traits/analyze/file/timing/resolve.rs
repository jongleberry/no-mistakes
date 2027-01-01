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
                    *value = self.resolve(default, local, outer);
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
        args: &Arguments,
    ) -> Option<Span> {
        self.value(expr, owner, args, 0)
    }

    fn value(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &Arguments,
        depth: usize,
    ) -> Option<Span> {
        // Initializers can point back to themselves.
        if depth >= 32 {
            return None;
        }
        let expr = expr.get_inner_expression();
        match expr {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                let mut scope = Some(owner);
                if let Some((_, _, value)) = self
                    .locals
                    .iter()
                    .rev()
                    .find(|(block, key, _)| *key == name && block.contains_inclusive(id.span))
                {
                    return self.initial(*value, owner, args, depth);
                }
                loop {
                    if let Some(span) = scope {
                        if let Some(i) = self.params[&span].iter().position(|p| *p == Some(name)) {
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
                        return self.initial(*value, owner, args, depth);
                    }
                    scope = self.parents[&scope?];
                }
            }
            Expression::StaticMemberExpression(member) => {
                let name = member.property.name.as_str();
                if matches!(member.object, Expression::ThisExpression(_)) {
                    return self.methods.iter().find_map(|(class, key, method)| {
                        (class.contains_inclusive(owner) && key == name).then_some(*method)
                    });
                }
                let object = self.value(&member.object, owner, args, depth + 1)?;
                let value = self.members.get(&object)?.get(name)?;
                self.value(value, owner, args, depth + 1)
            }
            Expression::CallExpression(call) => {
                let factory = self.value(&call.callee, owner, args, depth + 1)?;
                let [value] = self.returns.get(&factory)?.as_slice() else {
                    return None;
                };
                self.value(value, factory, args, depth + 1)
            }
            Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_)
            | Expression::ObjectExpression(_) => Some(expr.span()),
            _ => None,
        }
    }

    // A method named then is also legal on a synchronous API. Only defer
    // the continuation when its receiver is a known promise producer.
    pub(super) fn promise(&self, receiver: &Expression<'_>, owner: Span) -> bool {
        let mut expr = receiver;
        for _ in 0..=self.bindings.len() + self.calls.len() + 32 {
            match expr.get_inner_expression() {
                Expression::NewExpression(new) => return new.callee.is_specific_id("Promise"),
                Expression::CallExpression(call) => {
                    if call.callee.is_specific_id("fetch") {
                        return true;
                    }
                    let Expression::StaticMemberExpression(m) = &call.callee else {
                        return false;
                    };
                    if m.object.is_specific_id("Promise") {
                        return true;
                    }
                    if !matches!(m.property.name.as_str(), "then" | "catch" | "finally") {
                        return false;
                    }
                    expr = &m.object;
                }
                Expression::Identifier(id) => {
                    let Some(init) = self
                        .bindings
                        .get(&(Some(owner), id.name.as_str()))
                        .and_then(|value| self.initializers.get(value))
                    else {
                        return false;
                    };
                    expr = init;
                }
                _ => return false,
            }
        }
        false
    }

    fn initial(&self, span: Span, owner: Span, args: &Arguments, depth: usize) -> Option<Span> {
        match self.initializers.get(&span) {
            Some(expr) => self.value(expr, owner, args, depth + 1),
            None => Some(span),
        }
    }
}
