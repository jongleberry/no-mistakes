use super::super::{shared, Ctx};
use super::setup_paths;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use no_mistakes_playwright::playwright_config::DeviceNames;
use oxc_ast::ast::{Expression, IdentifierReference, ObjectExpression, ObjectPropertyKind};
use oxc_ast_visit::{walk, Visit};
use shared::PropertyLookup;
use std::collections::{BTreeMap, BTreeSet};

pub(super) enum Binding<'a> {
    Resolved(&'a Expression<'a>),
    Reassigned,
    Cycle,
}

pub(super) fn clean_bindings<'a>(ctx: &Ctx<'a, '_>) -> BTreeMap<String, &'a Expression<'a>> {
    ctx.bindings
        .iter()
        .filter(|(name, _)| !ctx.reassigned.contains(name.as_str()))
        .map(|(name, expr)| (name.clone(), *expr))
        .collect()
}

pub(super) fn resolve_binding<'a>(expr: &'a Expression<'a>, ctx: &Ctx<'a, '_>) -> Binding<'a> {
    let mut current = unwrap_ts_wrappers(expr);
    let mut seen = BTreeSet::new();
    loop {
        match current {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if ctx.reassigned.contains(name) {
                    return Binding::Reassigned;
                }
                let Some(next) = ctx.bindings.get(name) else {
                    return Binding::Resolved(current);
                };
                if !seen.insert(name) {
                    return Binding::Cycle;
                }
                current = unwrap_ts_wrappers(next);
            }
            _ => return Binding::Resolved(current),
        }
    }
}

pub(super) fn lookup<'a>(
    object: &'a ObjectExpression<'a>,
    key: &str,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    ctx: &Ctx<'a, '_>,
) -> PropertyLookup<'a> {
    let devices = DeviceNames::default();
    shared::property_lookup_literal_deep(object, key, safe, &ctx.reassigned, &devices)
}

pub(super) fn config_object<'a>(
    expr: &'a Expression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    ctx: &Ctx<'a, '_>,
) -> Result<Option<&'a ObjectExpression<'a>>, ()> {
    match resolve_binding(expr, ctx) {
        Binding::Reassigned | Binding::Cycle => Err(()),
        Binding::Resolved(resolved) => {
            let mut seen = BTreeSet::new();
            Ok(shared::plain_config_object(resolved, safe, &mut seen))
        }
    }
}

pub(super) fn resolve_path_string<'a>(
    expr: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> Option<String> {
    let Binding::Resolved(resolved) = resolve_binding(expr, ctx) else {
        return None;
    };
    if let Some(value) = shared::optional_string(resolved, ctx.source) {
        return Some(value);
    }
    if references_reassigned(resolved, ctx) {
        return None;
    }
    setup_paths::filename(resolved, ctx)
}

pub(super) fn is_nullish(expr: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(id) => {
            id.name == "undefined" && !ctx.bindings.contains_key("undefined")
        }
        _ => false,
    }
}

pub(super) fn initial_binding_has_workers(expr: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    let Some(init) = ctx.bindings.get(id.name.as_str()) else {
        return false;
    };
    matches!(unwrap_ts_wrappers(init), Expression::ObjectExpression(obj) if object_has_key(obj, "workers"))
}

pub(super) fn object_has_key(object: &ObjectExpression<'_>, key: &str) -> bool {
    object.properties.iter().any(|prop| {
        matches!(
            prop,
            ObjectPropertyKind::ObjectProperty(p)
                if shared::property_key_name(&p.key).as_deref() == Some(key)
        )
    })
}

fn references_reassigned(expr: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let mut visitor = ReassignedRefs {
        ctx,
        seen: BTreeSet::new(),
        found: false,
    };
    visitor.visit_expression(expr);
    visitor.found
}

struct ReassignedRefs<'a, 'b> {
    ctx: &'b Ctx<'a, 'b>,
    seen: BTreeSet<String>,
    found: bool,
}

impl<'a> Visit<'a> for ReassignedRefs<'a, '_> {
    fn visit_identifier_reference(&mut self, ident: &IdentifierReference<'a>) {
        if self.found {
            return;
        }
        let name = ident.name.as_str();
        if self.ctx.reassigned.contains(name) {
            self.found = true;
            return;
        }
        if !self.seen.insert(name.to_string()) {
            return;
        }
        if let Some(bound) = self.ctx.bindings.get(name) {
            self.visit_expression(bound);
        }
        walk::walk_identifier_reference(self, ident);
    }
}
