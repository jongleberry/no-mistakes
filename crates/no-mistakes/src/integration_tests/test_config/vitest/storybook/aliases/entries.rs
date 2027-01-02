use super::super::super::mappings::{entry_mapping, module_url_site, parse_find_literal};
use super::super::super::options::AliasFind;
use super::config_root;
use super::scope::Scope;
use crate::integration_tests::test_config::jest::mapper::slash_path;
use crate::integration_tests::types::{AliasResourceSite, ModuleNameMapping};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(super) fn collect_object<'a>(
    object: &'a ObjectExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    env: &BTreeMap<String, String>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if is_rollup_object(object) {
        collect_rollup_entry(object, scope, env, out);
        return;
    }
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            continue;
        };
        let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&prop.key) else {
            continue;
        };
        if let Some((target, site)) = resolve_target(&prop.value, scope) {
            let find = AliasFind::Prefix(key.into_owned());
            push_unique(out, entry_mapping(&find, Some(slash_path(&target)), site));
        }
    }
}

pub(super) fn collect_rollup_entry<'a>(
    object: &'a ObjectExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    env: &BTreeMap<String, String>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if let Some((find, target, site)) = rollup_entry(object, scope, env) {
        push_unique(out, entry_mapping(&find, Some(slash_path(&target)), site));
    }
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
    let (value, in_local) = scope.resolve_expr_scoped(expr);
    if in_local && scope.uses_shadowed_name(value) {
        return None;
    }
    let target = config_root(value, scope.ctx).ok().flatten()?;
    // Record a site only for inline `new URL(...)` replacements; a `const`
    // binding may be shared with an unread alias or a non-alias consumer.
    let site = module_url_site(expr, scope.ctx);
    Some((target, site))
}

fn rollup_entry<'a>(
    object: &'a ObjectExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    env: &BTreeMap<String, String>,
) -> Option<(AliasFind, PathBuf, Option<AliasResourceSite>)> {
    let mut find = None;
    let mut replacement = None;
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return None;
        };
        match no_mistakes_ts_facts::ast::property_key_name(&prop.key)?.as_ref() {
            "find" => find = parse_find(&prop.value, scope, env),
            "replacement" => replacement = resolve_target(&prop.value, scope),
            _ => return None,
        }
    }
    let (target, site) = replacement?;
    Some((find?, target, site))
}

fn parse_find<'a>(
    expr: &'a Expression<'a>,
    scope: &Scope<'a, '_, '_>,
    env: &BTreeMap<String, String>,
) -> Option<AliasFind> {
    if let Expression::Identifier(id) = crate::codebase::ts_source::unwrap_ts_wrappers(expr) {
        if let Some(value) = env.get(id.name.as_str()) {
            return Some(AliasFind::Prefix(value.clone()));
        }
    }
    parse_find_literal(scope.resolve_expr(expr))
}
