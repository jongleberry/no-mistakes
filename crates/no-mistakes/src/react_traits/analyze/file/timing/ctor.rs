//! Track constructor-installed instance members so calls such as `k.load()`
//! resolve unambiguous parameter properties or stay uncertain otherwise.
use super::{resolve::Arguments, Timing};
use oxc_ast::ast::{Argument, Expression};
use oxc_span::Span;

pub(super) enum CtorMember<'a> {
    Param(usize),
    Expr {
        ctor: Span,
        expr: &'a Expression<'a>,
    },
}

impl<'a> Timing<'a> {
    pub(super) fn record_ctor_member(
        &mut self,
        class: Span,
        name: Option<String>,
        member: CtorMember<'a>,
    ) {
        self.instances
            .assigned
            .entry(class)
            .or_default()
            .push(name.clone());
        if let Some(key) = name {
            self.instances
                .ctor_members
                .entry(class)
                .or_default()
                .entry(key)
                .or_default()
                .push(member);
        }
    }

    fn has_own_constructor(&self, class: Span) -> bool {
        self.methods
            .iter()
            .any(|(scope, key, _)| *scope == class && key == "constructor")
    }

    fn has_dynamic_assigned(&self, class: Span) -> bool {
        self.instances
            .assigned
            .get(&class)
            .is_some_and(|keys| keys.iter().any(Option::is_none))
    }

    pub(super) fn ctor_member_owner(
        &self,
        mut class: Span,
        name: &str,
        args: &mut Arguments,
        depth: usize,
    ) -> Option<Span> {
        for level in depth + 1..32 {
            if self.has_dynamic_assigned(class) {
                return None;
            }
            if self
                .instances
                .ctor_members
                .get(&class)
                .is_some_and(|members| members.contains_key(name))
            {
                return Some(class);
            }
            if self.has_own_constructor(class)
                || self
                    .instances
                    .fields
                    .get(&class)
                    .is_some_and(|fields| fields.contains_key(name))
            {
                return None;
            }
            class = self.base(class, args, level)?;
        }
        None
    }

    pub(super) fn site_ctor_member(
        &self,
        site: Span,
        class: Span,
        name: &str,
        args: &mut Arguments,
        depth: usize,
    ) -> Option<Span> {
        let owner = self.ctor_member_owner(class, name, args, depth)?;
        let [CtorMember::Param(index)] = self
            .instances
            .ctor_members
            .get(&owner)?
            .get(name)?
            .as_slice()
        else {
            return None;
        };
        let &(site_scope, new_expr) = self.instances.sites.get(&site)?;
        let expr = positional_arg(&new_expr.arguments, *index)?;
        self.value(expr, site_scope, args, depth + 1)
    }

    pub(super) fn ctor_member_sources(
        &self,
        site: Span,
        class: Span,
        name: &str,
        args: &Arguments,
    ) -> Option<Vec<(Span, &'a Expression<'a>, Arguments)>> {
        let mut captured = args.clone();
        let owner = self.ctor_member_owner(class, name, &mut captured, 0)?;
        let entries = self.instances.ctor_members.get(&owner)?.get(name)?;
        let &(site_scope, new_expr) = self.instances.sites.get(&site)?;
        let mut sources = Vec::new();
        for entry in entries {
            match entry {
                CtorMember::Param(index) => {
                    let expr = positional_arg(&new_expr.arguments, *index)?;
                    sources.push((site_scope, expr, captured.clone()));
                }
                CtorMember::Expr { ctor, expr } => {
                    let bound = self.bind_args(*ctor, &new_expr.arguments, site_scope, &captured);
                    sources.push((*ctor, *expr, bound));
                }
            }
        }
        Some(sources)
    }

    pub(super) fn class_ctor_expr_sources(
        &self,
        class: Span,
        name: &str,
        args: &Arguments,
    ) -> Option<Vec<(Span, &'a Expression<'a>, Arguments)>> {
        let mut captured = args.clone();
        let owner = self.ctor_member_owner(class, name, &mut captured, 0)?;
        let entries = self.instances.ctor_members.get(&owner)?.get(name)?;
        let mut sources = Vec::new();
        for entry in entries {
            let CtorMember::Expr { ctor, expr } = entry else {
                return None;
            };
            sources.push((*ctor, *expr, captured.clone()));
        }
        Some(sources)
    }

    pub(super) fn has_assigned_member(
        &self,
        mut class: Span,
        name: &str,
        args: &mut Arguments,
        include_dynamic: bool,
    ) -> bool {
        for level in 1..32 {
            if self.instances.assigned.get(&class).is_some_and(|keys| {
                keys.iter().any(|k| match k.as_deref() {
                    Some(n) => n == name,
                    None => include_dynamic,
                })
            }) {
                return true;
            }
            if self
                .instances
                .fields
                .get(&class)
                .is_some_and(|fields| fields.contains_key(name))
            {
                return false;
            }
            let Some(parent) = self.base(class, args, level) else {
                return false;
            };
            class = parent;
        }
        include_dynamic
    }
}

fn positional_arg<'a>(args: &'a [Argument<'a>], index: usize) -> Option<&'a Expression<'a>> {
    let prefix = args.get(..=index)?;
    if prefix.iter().any(Argument::is_spread) {
        return None;
    }
    prefix[index].as_expression().filter(|e| !e.is_undefined())
}
