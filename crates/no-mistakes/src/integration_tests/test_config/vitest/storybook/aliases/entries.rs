use super::super::super::mappings::{
    entry_mapping, module_url_site, parse_find_literal, uncovered_mapping,
};
use super::super::super::options::AliasFind;
use super::config_root;
use super::scope::{Resolved, Scope};
use crate::integration_tests::test_config::jest::mapper::slash_path;
use crate::integration_tests::types::{AliasResourceSite, ModuleNameMapping};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::path::PathBuf;

pub(super) fn collect_object<'a>(
    object: &'a ObjectExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if is_rollup_object(object) {
        collect_rollup_entry(object, scope, out);
        return;
    }
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            continue;
        };
        let Some((target, site)) = resolve_target(&prop.value, scope) else {
            continue;
        };
        match no_mistakes_ts_facts::ast::property_key_name(&prop.key) {
            Some(key) => {
                let find = AliasFind::Prefix(key.into_owned());
                push_unique(out, entry_mapping(&find, Some(slash_path(&target)), site));
            }
            None => push_unique(out, uncovered_mapping(slash_path(&target))),
        }
    }
}

pub(super) fn collect_rollup_entry<'a>(
    object: &'a ObjectExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    out: &mut Vec<ModuleNameMapping>,
) {
    let mut find = None;
    let mut replacement = None;
    let mut complete = true;
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            complete = false;
            continue;
        };
        match no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref() {
            Some("find") => find = parse_find(&prop.value, scope),
            Some("replacement") => replacement = resolve_target(&prop.value, scope),
            _ => complete = false,
        }
    }
    let Some((target, site)) = replacement else {
        return;
    };
    if complete {
        if let Some(find) = find {
            push_unique(out, entry_mapping(&find, Some(slash_path(&target)), site));
            return;
        }
    }
    push_unique(out, uncovered_mapping(slash_path(&target)));
}

fn is_rollup_object(object: &ObjectExpression<'_>) -> bool {
    object.properties.iter().any(|prop| {
        matches!(
            prop,
            ObjectPropertyKind::ObjectProperty(prop)
                if matches!(
                    no_mistakes_ts_facts::ast::property_key_name(&prop.key).as_deref(),
                    Some("find" | "replacement")
                )
        )
    })
}

fn push_unique(out: &mut Vec<ModuleNameMapping>, entry: ModuleNameMapping) {
    if !out.contains(&entry) {
        out.push(entry);
    }
}

fn resolve_target<'a>(
    expr: &'a Expression<'a>,
    scope: &Scope<'a, '_, '_>,
) -> Option<(PathBuf, Option<AliasResourceSite>)> {
    let Resolved::Expr(value, value_scope) = scope.resolve_expr_in_scope(expr) else {
        return None;
    };
    if value_scope.uses_shadowed_name(value) {
        return None;
    }
    let target = config_root(value, value_scope.ctx).ok().flatten()?;
    // Record a site only for inline `new URL(...)` replacements; a `const`
    // binding may be shared with an unread alias or a non-alias consumer.
    let site = module_url_site(expr, scope.ctx);
    Some((target, site))
}

fn parse_find<'a>(expr: &'a Expression<'a>, scope: &Scope<'a, '_, '_>) -> Option<AliasFind> {
    match scope.resolve_expr_in_scope(expr) {
        Resolved::Literal(value) => Some(AliasFind::Prefix(value)),
        Resolved::Expr(value, _) => parse_find_literal(value),
    }
}
