use super::super::super::mappings::entry_mapping;
use super::super::super::options::AliasFind;
use super::{config_root, shared};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::jest::mapper::slash_path;
use crate::integration_tests::test_config::shared_project_arrays::Context as Ctx;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(super) fn collect_object(
    object: &ObjectExpression<'_>,
    ctx: &Ctx<'_, '_>,
    env: &BTreeMap<String, String>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if let Some((find, replacement)) = rollup_entry(object, ctx, env) {
        push_unique(out, entry_mapping(&find, Some(slash_path(&replacement))));
        return;
    }
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            continue;
        };
        let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&prop.key) else {
            continue;
        };
        if let Some(target) = resolve_target(&prop.value, ctx) {
            let find = AliasFind::Prefix(key.into_owned());
            push_unique(out, entry_mapping(&find, Some(slash_path(&target))));
        }
    }
}

fn push_unique(out: &mut Vec<ModuleNameMapping>, entry: ModuleNameMapping) {
    if !out.contains(&entry) {
        out.push(entry);
    }
}

fn resolve_target(expr: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Option<PathBuf> {
    let value = unwrap_ts_wrappers(shared::expression_value(expr, &ctx.bindings));
    config_root(value, ctx).ok().flatten()
}

fn rollup_entry(
    object: &ObjectExpression<'_>,
    ctx: &Ctx<'_, '_>,
    env: &BTreeMap<String, String>,
) -> Option<(AliasFind, PathBuf)> {
    let mut find = None;
    let mut replacement = None;
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return None;
        };
        match no_mistakes_ts_facts::ast::property_key_name(&prop.key)?.as_ref() {
            "find" => find = parse_find(&prop.value, ctx, env),
            "replacement" => replacement = resolve_target(&prop.value, ctx),
            _ => return None,
        }
    }
    Some((find?, replacement?))
}

fn parse_find(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    env: &BTreeMap<String, String>,
) -> Option<AliasFind> {
    match unwrap_ts_wrappers(shared::expression_value(expr, &ctx.bindings)) {
        Expression::Identifier(id) => env.get(id.name.as_str()).cloned().map(AliasFind::Prefix),
        Expression::StringLiteral(s) => {
            Some(AliasFind::Prefix(crate::ast::js_literal(s).into_owned()))
        }
        Expression::RegExpLiteral(rx) if rx.regex.flags.is_empty() => {
            let pattern = rx.regex.pattern.text.as_str();
            regress::Regex::new(pattern).ok()?;
            Some(AliasFind::Regex(pattern.to_owned()))
        }
        _ => None,
    }
}
