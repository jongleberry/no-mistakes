//! Memo and lazy state initializers run now. Their results and the value
//! stored in a ref run only when a consumer invokes them.
use super::{Timing, When};
use crate::react_traits::analyze::components::react_callee_name;
use oxc_ast::ast::{
    ArrayPatternElement, BindingPattern, CallExpression, Expression, VariableDeclarator,
};
use oxc_span::{GetSpan, Span};

impl<'a> Timing<'a> {
    pub(super) fn state_binding(&mut self, decl: &'a VariableDeclarator<'a>) {
        let BindingPattern::ArrayPattern(pattern) = &decl.id else {
            return;
        };
        let Some(ArrayPatternElement::BindingIdentifier(id)) = pattern.elements.first() else {
            return;
        };
        let Some(init) = &decl.init else { return };
        if matches!(init.get_inner_expression(), Expression::CallExpression(call)
            if react_callee_name(&call.callee) == Some("useState"))
        {
            self.state_values.insert(init.get_inner_expression().span());
            self.declare(id.name.as_str(), init);
        }
    }

    pub(super) fn ref_member(&mut self, call: &'a CallExpression<'a>) {
        if react_callee_name(&call.callee) == Some("useRef") {
            if let Some(value) = call.arguments.first().and_then(|arg| arg.as_expression()) {
                self.parents.insert(call.span, self.owner);
                self.members
                    .entry(call.span)
                    .or_default()
                    .insert("current".into(), value);
            }
        }
    }

    pub(super) fn initializer<'b>(
        &self,
        call: &'b CallExpression<'b>,
    ) -> Option<&'b Expression<'b>> {
        if self.state_values.contains(&call.span)
            || react_callee_name(&call.callee) == Some("useMemo")
        {
            return call.arguments.first()?.as_expression();
        }
        None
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
                        .map(|&(_, init)| init)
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
}

pub(super) fn callback(
    callee: &Expression<'_>,
    index: usize,
    event: bool,
    promise: bool,
    array: bool,
) -> When {
    use When::{Deferred, Render, Unknown};
    match react_callee_name(callee) {
        Some("useMemo" | "useState") if index == 0 => Render,
        Some(
            "useEffect"
            | "useLayoutEffect"
            | "useInsertionEffect"
            | "useCallback"
            | "useRef"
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
            ) if index == 0 && array => Render,
            Some("handleSubmit") if event => Deferred,
            Some("then" | "catch" | "finally") if promise => Deferred,
            Some("addEventListener" | "setTimeout" | "setInterval") => Deferred,
            _ => Unknown,
        },
    }
}
