//! Track each constructed value by its construction site. A helper can take the
//! instance as an argument without invoking any of its methods.
use super::{resolve::Arguments, Timing};
use crate::fx::FxHashMap;
use oxc_ast::ast::{Class, Expression, NewExpression};
use oxc_span::Span;

#[derive(Default)]
pub(super) struct Instances<'a> {
    pub(super) assigned: FxHashMap<Span, Vec<Option<String>>>,
    pub(super) ctor_members: FxHashMap<Span, FxHashMap<String, Vec<super::ctor::CtorMember<'a>>>>,
    pub(super) global_bases: crate::fx::FxHashSet<Span>,
    pub(super) sites: FxHashMap<Span, (Span, &'a NewExpression<'a>)>,
    pub(super) classes: FxHashMap<Span, &'a Class<'a>>,
    pub(super) fields: FxHashMap<Span, FxHashMap<String, &'a Expression<'a>>>,
}

impl<'a> Timing<'a> {
    pub(super) fn record_new(&mut self, expr: &'a NewExpression<'a>) {
        self.instances
            .sites
            .insert(expr.span, (self.owner.unwrap_or(expr.span), expr));
        if let Some(owner) = self.owner {
            self.handled(&expr.callee);
            for arg in expr
                .arguments
                .iter()
                .filter_map(oxc_ast::ast::Argument::as_expression)
            {
                self.record_arg_source(owner, arg);
            }
            self.constructions
                .entry(owner)
                .or_default()
                .push(&expr.callee);
        }
    }

    pub(super) fn enclosing_class(&self, owner: Span) -> Option<Span> {
        self.instances
            .classes
            .keys()
            .copied()
            .filter(|class| class.contains_inclusive(owner))
            .min_by_key(|span| span.size())
    }

    pub(super) fn instance_class(
        &self,
        site: Span,
        args: &mut Arguments,
        depth: usize,
    ) -> Option<Span> {
        let &(scope, new_expr) = self.instances.sites.get(&site)?;
        self.value(&new_expr.callee, scope, args, depth + 1)
    }

    pub(super) fn instance_member(
        &self,
        receiver: &Expression<'_>,
        name: &str,
        owner: Span,
        args: &mut Arguments,
        depth: usize,
    ) -> Option<Span> {
        let class = match receiver.get_inner_expression() {
            Expression::ThisExpression(_) => {
                let c = self.enclosing_class(owner)?;
                return (!self.has_assigned_member(c, name, args, true))
                    .then(|| self.class_member(c, name, args, depth))
                    .flatten();
            }
            Expression::Super(_) => {
                let base = self.base(self.enclosing_class(owner)?, args, depth + 1)?;
                return self.class_member(base, name, args, depth);
            }
            _ => {
                let object = self.value(receiver, owner, args, depth + 1)?;
                if let Some(value) = self.members.get(&object).and_then(|m| m.get(name)) {
                    return self.value(value, object, args, depth + 1);
                }
                object
            }
        };
        let site = class;
        let class = self.instance_class(site, args, depth)?;
        let member = self.class_member(class, name, args, depth);
        if self.has_assigned_member(class, name, args, true) {
            return if member.is_none() {
                self.site_ctor_member(site, class, name, args, depth)
            } else {
                None
            };
        }
        member
    }

    pub(super) fn base(&self, class: Span, args: &mut Arguments, depth: usize) -> Option<Span> {
        let base = &self
            .instances
            .classes
            .get(&class)?
            .heritage
            .as_ref()?
            .expression;
        self.value(base, class, args, depth)
    }

    pub(super) fn class_member(
        &self,
        mut class: Span,
        name: &str,
        args: &mut Arguments,
        depth: usize,
    ) -> Option<Span> {
        // Cyclic or deeply indirect bases fall back to an incomplete result.
        for level in depth + 1..32 {
            if let Some(value) = self
                .instances
                .fields
                .get(&class)
                .and_then(|fields| fields.get(name))
            {
                return self.value(value, class, args, level);
            }
            if let Some((_, _, method)) = self
                .methods
                .iter()
                .find(|(scope, key, _)| *scope == class && key == name)
            {
                return Some(*method);
            }
            class = self.base(class, args, level)?;
        }
        None
    }

    // Called only for an unresolved invocation in a reachable body. Opaque
    // library instances such as Date are relevant only for possible render calls.
    pub(super) fn missing_dispatch(
        &self,
        callee: &Expression<'_>,
        owner: Span,
        args: &mut Arguments,
    ) -> bool {
        let Some(member) = callee.as_member_expression() else {
            return false;
        };
        let receiver = member.object().get_inner_expression();
        let name = member.static_property_name();
        let key = name.as_ref().and_then(|k| k.as_str());
        let is_render = name.as_ref().is_some_and(|k| k == "render");
        if matches!(key, Some("call" | "apply" | "bind")) {
            if let Some(inner) = receiver.as_member_expression() {
                let inner_render = inner.static_property_name().is_some_and(|k| k == "render");
                return (inner_render
                    && self.resolve(receiver, owner, &mut args.clone()).is_some())
                    || self.missing_dispatch(receiver, owner, args);
            }
        }
        if matches!(
            receiver,
            Expression::ThisExpression(_) | Expression::Super(_)
        ) {
            return self.enclosing_class(owner).is_some_and(|class| {
                is_render
                    || name.is_none()
                    || key.is_some_and(|k| self.has_assigned_member(class, k, args, true))
            });
        }
        let Some(site) = self.resolve(receiver, owner, args) else {
            // Callback parameters and joins can hide the construction site.
            return self.instances.sites.values().any(|(scope, new_expr)| {
                let mut captured = args.clone();
                self.resolve(&new_expr.callee, *scope, &mut captured)
                    .is_some_and(|class| {
                        if is_render || name.is_none() {
                            self.selectable(class, key, &mut captured)
                        } else {
                            key.is_some_and(|k| {
                                self.has_assigned_member(class, k, &mut captured, false)
                            })
                        }
                    })
            });
        };
        self.instances.sites.contains_key(&site)
            && (is_render
                || self.instance_class(site, args, 0).is_some_and(|class| {
                    self.instances.classes.contains_key(&class)
                        && (name.is_none()
                            || key.is_none_or(|k| {
                                self.ctor_member_owner(class, k, args, 0).is_none()
                                    && self.selectable(class, Some(k), args)
                            }))
                }))
    }
}
