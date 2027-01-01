//! Track each constructed value by its construction site. A helper can take the
//! instance as an argument without invoking any of its methods.
use super::{resolve::Arguments, Timing};
use crate::fx::FxHashMap;
use oxc_ast::ast::{Class, Expression, NewExpression};
use oxc_span::Span;

#[derive(Default)]
pub(super) struct Instances<'a> {
    pub(super) sites: FxHashMap<Span, (Span, &'a Expression<'a>)>,
    pub(super) classes: FxHashMap<Span, &'a Class<'a>>,
    pub(super) fields: FxHashMap<Span, FxHashMap<String, &'a Expression<'a>>>,
}

impl<'a> Timing<'a> {
    pub(super) fn record_new(&mut self, expr: &'a NewExpression<'a>) {
        self.instances
            .sites
            .insert(expr.span, (self.owner.unwrap_or(expr.span), &expr.callee));
        if let Some(owner) = self.owner {
            self.handled(&expr.callee);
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
        let &(scope, callee) = self.instances.sites.get(&site)?;
        self.value(callee, scope, args, depth + 1)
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
            Expression::ThisExpression(_) => self.enclosing_class(owner)?,
            Expression::Super(_) => self.base(self.enclosing_class(owner)?, args, depth + 1)?,
            _ => {
                let object = self.value(receiver, owner, args, depth + 1)?;
                if let Some(value) = self
                    .members
                    .get(&object)
                    .and_then(|members| members.get(name))
                {
                    return self.value(value, object, args, depth + 1);
                }
                self.instance_class(object, args, depth)?
            }
        };
        self.class_member(class, name, args, depth)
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

    // An unknown key can select any instance method or field, including
    // inherited members, but cannot invoke a constructor as an ordinary method.
    fn selectable(&self, mut class: Span, name: Option<&str>, args: &mut Arguments) -> bool {
        for level in 1..32 {
            let matches = |key: &str| key != "constructor" && name.is_none_or(|n| n == key);
            if self
                .methods
                .iter()
                .any(|(scope, key, _)| *scope == class && matches(key))
                || self
                    .instances
                    .fields
                    .get(&class)
                    .is_some_and(|fields| fields.keys().any(|key| matches(key)))
            {
                return true;
            }
            let Some(base) = self.base(class, args, level) else {
                break;
            };
            class = base;
        }
        false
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
        if matches!(
            name.and_then(|key| key.as_str()),
            Some("call" | "apply" | "bind")
        ) && receiver
            .as_member_expression()
            .is_some_and(|m| m.static_property_name().is_some_and(|key| key == "render"))
        {
            return self.resolve(receiver, owner, &mut args.clone()).is_some()
                || self.missing_dispatch(receiver, owner, args);
        }
        if name.is_some_and(|key| key != "render") {
            return false;
        }
        if matches!(
            receiver,
            Expression::ThisExpression(_) | Expression::Super(_)
        ) {
            return self.enclosing_class(owner).is_some();
        }
        let Some(site) = self.resolve(receiver, owner, args) else {
            // Callback parameters and joins can hide the construction site.
            return self.instances.sites.values().any(|(scope, callee)| {
                let mut captured = args.clone();
                self.resolve(callee, *scope, &mut captured)
                    .is_some_and(|class| {
                        self.selectable(class, name.and_then(|key| key.as_str()), &mut captured)
                    })
            });
        };
        self.instances.sites.contains_key(&site)
            && (name.is_some()
                || self
                    .instance_class(site, args, 0)
                    .is_some_and(|class| self.instances.classes.contains_key(&class)))
    }
}
