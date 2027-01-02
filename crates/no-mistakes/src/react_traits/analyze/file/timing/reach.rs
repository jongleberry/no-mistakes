//! Follow values at their use sites. A failed lookup can still have local
//! candidates, such as the different return values of a factory.
use super::{resolve::Arguments, Timing, When};
use crate::react_traits::analyze::jsx_resolve::element_root_and_suffix;
use oxc_ast::ast::{Expression, JSXOpeningElement};
use oxc_span::Span;

#[derive(Default)]
pub(super) struct Pending {
    calls: Vec<(Span, Arguments, When)>,
    pub(super) incomplete: bool,
}

impl Pending {
    pub(super) fn push(&mut self, call: (Span, Arguments, When)) {
        self.calls.push(call);
    }

    pub(super) fn pop(&mut self) -> Option<(Span, Arguments, When)> {
        self.calls.pop()
    }
}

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
                if let Some((scope, source)) = self
                    .binding(&name, tag.span, owner, args)
                    .and_then(|span| self.binding_source(span, owner))
                {
                    let path = suffix.as_deref().into_iter().map(Some).collect();
                    self.lost_path(source, scope, args, path, pending);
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
