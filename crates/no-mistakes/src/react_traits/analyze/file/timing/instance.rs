//! Track each constructed value by its construction site. A helper can take the
//! instance as an argument without invoking any of its methods.
use super::{resolve::Arguments, Timing};
use oxc_ast::ast::{Class, Expression, NewExpression};
use oxc_span::Span;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Instances<'a> {
    pub(super) sites: HashMap<Span, (Span, &'a Expression<'a>)>,
    pub(super) classes: HashMap<Span, &'a Class<'a>>,
    pub(super) fields: HashMap<(Span, String), &'a Expression<'a>>,
}

impl<'a> Timing<'a> {
    pub(super) fn record_new(&mut self, expr: &'a NewExpression<'a>) {
        if let Some(owner) = self.owner {
            self.handled(&expr.callee);
            self.instances
                .sites
                .insert(expr.span, (owner, &expr.callee));
            self.constructions
                .entry(owner)
                .or_default()
                .push(&expr.callee);
        }
    }

    fn enclosing_class(&self, owner: Span) -> Option<Span> {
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
        let mut class = if matches!(
            receiver.get_inner_expression(),
            Expression::ThisExpression(_)
        ) {
            self.enclosing_class(owner)?
        } else {
            let object = self.value(receiver, owner, args, depth + 1)?;
            if let Some(value) = self
                .members
                .get(&object)
                .and_then(|members| members.get(name))
            {
                return self.value(value, owner, args, depth + 1);
            }
            self.instance_class(object, args, depth)?
        };
        // Cyclic or deeply indirect bases fall back to an incomplete result.
        for level in depth + 1..32 {
            if let Some(value) = self.instances.fields.get(&(class, name.to_owned())) {
                return self.value(value, owner, args, level);
            }
            if let Some((_, _, method)) = self
                .methods
                .iter()
                .find(|(scope, key, _)| *scope == class && key == name)
            {
                return Some(*method);
            }
            let base = &self
                .instances
                .classes
                .get(&class)?
                .heritage
                .as_ref()?
                .expression;
            class = self.value(base, self.parents[&class].unwrap_or(owner), args, level)?;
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
        if matches!(receiver, Expression::ThisExpression(_)) {
            return name.is_some_and(|key| key == "render");
        }
        let Some(site) = self.resolve(receiver, owner, args) else {
            return false;
        };
        self.instances.sites.contains_key(&site)
            && (name.is_none_or(|key| key == "render")
                || self
                    .instance_class(site, args, 0)
                    .is_some_and(|class| self.instances.classes.contains_key(&class)))
    }
}
