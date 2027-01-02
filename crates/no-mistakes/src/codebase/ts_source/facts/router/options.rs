use super::{Config, Directory, Flat};
use oxc_ast::ast::{Expression, ObjectPropertyKind};

pub(super) fn string(expr: &Expression<'_>) -> Option<String> {
    match expr.get_inner_expression() {
        Expression::StringLiteral(s) => Some(s.value.as_str()?.to_owned()),
        _ => None,
    }
}

pub(super) fn parse_flat(expr: &Expression<'_>, flat: &mut Flat) -> bool {
    let Expression::ObjectExpression(obj) = expr else {
        flat.root_unknown = true;
        flat.ignored_unknown = true;
        return true;
    };
    let mut incomplete = false;
    for prop in &obj.properties {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            flat.root_unknown = true;
            flat.ignored_unknown = true;
            incomplete = true;
            continue;
        };
        let Some(name) = p.key.static_name() else {
            flat.root_unknown = true;
            flat.ignored_unknown = true;
            incomplete = true;
            continue;
        };
        match name.as_str() {
            Some("rootDirectory") => match string(&p.value) {
                Some(s) => {
                    flat.root = Some(s);
                    flat.root_unknown = false;
                }
                None => {
                    flat.root = None;
                    flat.root_unknown = true;
                    incomplete = true;
                }
            },
            Some("ignoredRouteFiles") => match string_array(&p.value) {
                Some(list) => {
                    flat.ignored = list;
                    flat.ignored_unknown = false;
                }
                None => {
                    flat.ignored.clear();
                    flat.ignored_unknown = true;
                    incomplete = true;
                }
            },
            _ => {}
        }
    }
    incomplete
}

pub(super) fn parse_config(expr: &Expression<'_>, flat: &mut Flat, config: &mut Config) {
    let Expression::ObjectExpression(obj) = expr else {
        config.directory = Directory::Unknown;
        config.incomplete = true;
        flat.root_unknown = true;
        flat.ignored_unknown = true;
        return;
    };
    for prop in &obj.properties {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            config.incomplete = true;
            config.directory = Directory::Unknown;
            flat.root_unknown = true;
            flat.ignored_unknown = true;
            continue;
        };
        let Some(name) = p.key.static_name() else {
            config.incomplete = true;
            config.directory = Directory::Unknown;
            flat.root_unknown = true;
            flat.ignored_unknown = true;
            continue;
        };
        match name.as_str() {
            Some("appDirectory") => match string(&p.value) {
                Some(s) => config.directory = Directory::Known(s),
                None => {
                    config.directory = Directory::Unknown;
                    config.incomplete = true;
                }
            },
            Some("rootDirectory") => match string(&p.value) {
                Some(s) => {
                    flat.root = Some(s);
                    flat.root_unknown = false;
                }
                None => {
                    flat.root = None;
                    flat.root_unknown = true;
                    config.incomplete = true;
                }
            },
            Some("ignoredRouteFiles") => match string_array(&p.value) {
                Some(list) => {
                    flat.ignored = list;
                    flat.ignored_unknown = false;
                }
                None => {
                    flat.ignored.clear();
                    flat.ignored_unknown = true;
                    config.incomplete = true;
                }
            },
            Some("routes") => config.incomplete = true,
            Some("presets") => {
                if !matches!(
                    p.value.get_inner_expression(),
                    Expression::ArrayExpression(a) if a.elements.is_empty()
                ) {
                    config.incomplete = true;
                    flat.root_unknown = true;
                    flat.ignored_unknown = true;
                    if config.directory == Directory::Default {
                        config.directory = Directory::Unknown;
                    }
                }
            }
            Some("future") => parse_future(&p.value, flat, config),
            _ => {}
        }
    }
}

fn parse_future(expr: &Expression<'_>, flat: &mut Flat, config: &mut Config) {
    let Expression::ObjectExpression(obj) = expr.get_inner_expression() else {
        config.incomplete = true;
        flat.root_unknown = true;
        return;
    };
    for prop in &obj.properties {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            config.incomplete = true;
            flat.root_unknown = true;
            continue;
        };
        let Some(name) = p.key.static_name() else {
            config.incomplete = true;
            flat.root_unknown = true;
            continue;
        };
        if name.as_str() == Some("v3_routeConfig") {
            match p.value.get_inner_expression() {
                Expression::BooleanLiteral(b) => config.route_config = b.value,
                _ => {
                    config.incomplete = true;
                    flat.root_unknown = true;
                }
            }
        }
    }
}

fn string_array(expr: &Expression<'_>) -> Option<Vec<String>> {
    let Expression::ArrayExpression(items) = expr.get_inner_expression() else {
        return None;
    };
    items
        .elements
        .iter()
        .map(|e| string(e.as_expression()?))
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "options_tests.rs"]
mod tests;
