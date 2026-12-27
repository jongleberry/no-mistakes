use super::{Base, Inherit, Replace, SuiteOptions, Unknown};
use oxc_ast::ast::{Expression, Function, FunctionBody, ObjectPropertyKind, Statement};

pub type KeyStatus<'a> = dyn Fn(&Expression<'_>) -> Option<bool> + 'a;

fn empty(value: &Expression<'_>) -> bool {
    match value.get_inner_expression() {
        Expression::NullLiteral(_) => true,
        Expression::BooleanLiteral(flag) => !flag.value,
        Expression::Identifier(id) => id.name == "undefined",
        _ => false,
    }
}

pub(super) fn literal(value: &Expression<'_>, keys: &KeyStatus<'_>) -> SuiteOptions {
    if empty(value) {
        return Inherit;
    }
    let Expression::ObjectExpression(object) = value.get_inner_expression() else {
        return Unknown;
    };
    let mut result = Inherit;
    for entry in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = entry else {
            result = Unknown;
            continue;
        };
        let Some(key) = no_mistakes_ts_facts::syntax_helpers::static_property_key_name(&prop.key)
        else {
            if prop.key.as_expression().and_then(keys) != Some(true) {
                result = SuiteOptions::Ambiguous;
            }
            continue;
        };
        if key == "baseURL" {
            // A final explicit base wins over earlier spreads, including
            // Playwright device presets. A later spread can still change it.
            result = match prop.value.get_inner_expression() {
                Expression::StringLiteral(s) => {
                    s.value.as_str().map_or(Unknown, |s| Base(s.to_owned()))
                }
                _ => Unknown,
            };
        } else if crate::playwright_urls::overrides_project_page(&key) {
            return Replace;
        }
    }
    result
}

fn returned(body: &FunctionBody<'_>, keys: &KeyStatus<'_>) -> SuiteOptions {
    match body.statements.as_slice() {
        [Statement::ReturnStatement(ret)] => ret
            .argument
            .as_ref()
            .map_or(Unknown, |value| literal(value, keys)),
        _ => Unknown,
    }
}

pub fn function_options(function: &Function<'_>, keys: &KeyStatus<'_>) -> SuiteOptions {
    if function.r#async || function.generator {
        return Unknown;
    }
    function
        .body
        .as_deref()
        .map_or(Unknown, |body| returned(body, keys))
}

pub fn factory_options(value: &Expression<'_>, keys: &KeyStatus<'_>) -> Option<SuiteOptions> {
    match value.get_inner_expression() {
        Expression::FunctionExpression(f) => Some(function_options(f, keys)),
        Expression::ArrowFunctionExpression(f) if !f.r#async => {
            Some(f.get_expression().map_or_else(
                || {
                    f.get_function_body()
                        .map_or(Unknown, |body| returned(body, keys))
                },
                |value| literal(value, keys),
            ))
        }
        _ => None,
    }
}
