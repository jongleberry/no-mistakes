//! Follow values at their use sites. A failed lookup can still have local
//! candidates, such as the different return values of a factory.
use super::{resolve::Arguments, Timing, When};
use crate::react_traits::analyze::jsx_resolve::element_root_and_suffix;
use oxc_ast::ast::{Expression, JSXOpeningElement};
use oxc_span::{GetSpan, Span};

pub(super) type Pending = Vec<(Span, Arguments, When)>;

impl Timing<'_> {
    // A new expression constructs an instance without invoking its render method.
    pub(super) fn construct(
        &self,
        owner: Span,
        args: &Arguments,
        when: When,
        pending: &mut Pending,
    ) {
        for callee in self.constructions.get(&owner).into_iter().flatten() {
            let mut captured = args.clone();
            if let Some(class) = self.resolve(callee, owner, &mut captured) {
                if self.instances.classes.contains_key(&class) {
                    self.expand(class, captured, when, false, pending);
                } else {
                    pending.push((class, captured, when.min(When::Unknown)));
                }
            } else if when != When::Deferred {
                self.lost(callee, owner, args, pending);
            }
        }
    }

    pub(super) fn enqueue(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &Arguments,
        when: When,
        pending: &mut Pending,
    ) {
        let mut captured = args.clone();
        if let Some(span) = self.resolve(expr, owner, &mut captured) {
            // An opaque consumer may invoke render. A known helper instead
            // binds the instance to its parameter and follows actual calls.
            let target = if when == When::Unknown {
                self.instance_class(span, &mut captured, 0).unwrap_or(span)
            } else {
                span
            };
            pending.push((target, captured, when));
        } else if when != When::Deferred {
            self.lost(expr, owner, args, pending);
        }
    }

    pub(super) fn lost(
        &self,
        expr: &Expression<'_>,
        owner: Span,
        args: &Arguments,
        pending: &mut Pending,
    ) {
        let mut captured = args.clone();
        // A stored result has the same possible origins as an immediate call.
        let mut expr = expr.get_inner_expression();
        let mut seen = crate::fx::fx_set();
        loop {
            if self.ambiguous.contains_key(&expr.span()) {
                self.alternatives(expr, owner, args, pending);
                return;
            }
            let Expression::Identifier(id) = expr else {
                break;
            };
            let Some(span) = self.binding(id.name.as_str(), id.span, owner, args) else {
                return;
            };
            if !seen.insert(span) {
                return;
            }
            let Some(init) = self.initializers.get(&span) else {
                return;
            };
            expr = init.get_inner_expression();
        }
        match expr {
            Expression::ConditionalExpression(_) | Expression::LogicalExpression(_) => {
                self.alternatives(expr, owner, args, pending);
            }
            Expression::CallExpression(call) => {
                let init = self.initializer(call);
                if let Some(factory) =
                    self.resolve(init.unwrap_or(&call.callee), owner, &mut captured)
                {
                    if let Some(returns) = self.returns.get(&factory) {
                        let values = call
                            .arguments
                            .iter()
                            .map(|a| {
                                a.as_expression()
                                    .and_then(|e| self.resolve(e, owner, &mut captured))
                            })
                            .collect();
                        let mut bound = if init.is_some() {
                            captured
                        } else {
                            self.arguments(factory, call, &captured, values, 0)
                        };
                        for result in returns {
                            if let Some(span) = self.resolve(result, factory, &mut bound) {
                                pending.push((span, bound.clone(), When::Unknown));
                            }
                        }
                    }
                }
            }
            Expression::StaticMemberExpression(m) => {
                if let Some(object) = self.resolve(&m.object, owner, &mut captured) {
                    if self.members.contains_key(&object)
                        && !self.members[&object].contains_key(m.property.name.as_str())
                    {
                        pending.push((object, captured, When::Unknown));
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn jsx(
        &self,
        tag: &JSXOpeningElement<'_>,
        owner: Span,
        args: &Arguments,
        when: When,
        pending: &mut Pending,
    ) {
        let (Some(name), suffix) = element_root_and_suffix(&tag.name) else {
            return;
        };
        let mut captured = args.clone();
        let Some(mut span) = self.lookup(&name, tag.span, owner, &mut captured, 0) else {
            if when != When::Deferred {
                if let Some(init) = self
                    .binding(&name, tag.span, owner, args)
                    .and_then(|s| self.initializers.get(&s))
                {
                    self.lost(init, owner, args, pending);
                }
            }
            return;
        };
        // File-level components have their own report and child edges.
        if let Some(key) = suffix {
            let Some(member) = self.members.get(&span).and_then(|m| m.get(&key)) else {
                pending.push((span, captured, When::Unknown));
                return;
            };
            let Some(value) = self.resolve(member, owner, &mut captured) else {
                self.lost(member, owner, args, pending);
                return;
            };
            span = value;
        }
        // A subclass of a local component is not itself discovered as a
        // file-level React declaration. No child edge will expand it for us.
        if self.parents.get(&span).is_some_and(Option::is_some)
            || self.instances.classes.get(&span).is_some_and(|class| {
                !crate::react_traits::analyze::components::is_class_component(class)
            })
        {
            pending.push((span, captured, when));
        }
    }
}
