use super::shared;
use super::targets::{resolve_target, substitute_template};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::jest::mapper::slash_path;
use crate::integration_tests::test_config::shared_project_arrays::Context as Ctx;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) fn push_unique(out: &mut Vec<ModuleNameMapping>, entry: ModuleNameMapping) {
    if !out.contains(&entry) {
        out.push(entry);
    }
}

pub(super) fn collect_object(
    object: &ObjectExpression<'_>,
    ctx: &Ctx<'_, '_>,
    env: &BTreeMap<String, String>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if let Some((find, replacement)) = rollup_entry(object, ctx, env) {
        push_unique(out, mapping_for(find, &replacement));
        return;
    }
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            continue;
        };
        let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&prop.key) else {
            continue;
        };
        if let Some(target) = resolve_target(&prop.value, ctx, env) {
            push_unique(out, mapping_for(Find::Prefix(key.into_owned()), &target));
        }
    }
}

enum Find {
    Prefix(String),
    Regex(String),
}

fn mapping_for(find: Find, target: &Path) -> ModuleNameMapping {
    let raw_path = slash_path(target);
    let escaped_path = raw_path.replace('$', "$$");
    match find {
        Find::Prefix(key) => ModuleNameMapping {
            pattern: format!("^{}(/.*)?$", regex::escape(&key)),
            replacements: vec![format!("{escaped_path}$1")],
            require_from: None,
        },
        Find::Regex(pattern) => {
            if !pattern.ends_with('$') && !pattern.contains('(') {
                ModuleNameMapping {
                    pattern: format!("{pattern}(.*)$"),
                    replacements: vec![format!("{escaped_path}$1")],
                    require_from: None,
                }
            } else {
                ModuleNameMapping {
                    pattern,
                    replacements: vec![raw_path],
                    require_from: None,
                }
            }
        }
    }
}

fn rollup_entry(
    object: &ObjectExpression<'_>,
    ctx: &Ctx<'_, '_>,
    env: &BTreeMap<String, String>,
) -> Option<(Find, PathBuf)> {
    let mut find = None;
    let mut replacement = None;
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return None;
        };
        match no_mistakes_ts_facts::ast::property_key_name(&prop.key)?.as_ref() {
            "find" => find = parse_find(&prop.value, ctx, env),
            "replacement" => replacement = resolve_target(&prop.value, ctx, env),
            "customResolver" => {}
            _ => return None,
        }
    }
    Some((find?, replacement?))
}

fn parse_find(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    env: &BTreeMap<String, String>,
) -> Option<Find> {
    match unwrap_ts_wrappers(shared::expression_value(expr, &ctx.bindings)) {
        Expression::Identifier(id) => env.get(id.name.as_str()).cloned().map(Find::Prefix),
        Expression::StringLiteral(s) => Some(Find::Prefix(crate::ast::js_literal(s).into_owned())),
        Expression::RegExpLiteral(rx) if rx.regex.flags.is_empty() => {
            let pattern = rx.regex.pattern.text.as_str();
            regress::Regex::new(pattern).ok()?;
            Some(Find::Regex(pattern.to_owned()))
        }
        Expression::TemplateLiteral(template) => {
            substitute_template(template, env).map(Find::Prefix)
        }
        _ => None,
    }
}
