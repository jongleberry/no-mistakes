use super::{Base, Inherit, Replace, SuiteOptions, Unknown};
use oxc_ast::ast::{Expression, Function, FunctionBody, ObjectPropertyKind, Statement};

pub(super) fn literal(value: &Expression<'_>) -> SuiteOptions {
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
            result = Unknown;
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

fn returned(body: &FunctionBody<'_>) -> SuiteOptions {
    match body.statements.as_slice() {
        [Statement::ReturnStatement(ret)] => ret.argument.as_ref().map_or(Unknown, literal),
        _ => Unknown,
    }
}

pub fn function_options(function: &Function<'_>) -> SuiteOptions {
    if function.r#async || function.generator {
        return Unknown;
    }
    function.body.as_deref().map_or(Unknown, returned)
}

pub fn factory_options(value: &Expression<'_>) -> Option<SuiteOptions> {
    match value.get_inner_expression() {
        Expression::FunctionExpression(f) => Some(function_options(f)),
        Expression::ArrowFunctionExpression(f) if !f.r#async => Some(
            f.get_expression()
                .map_or_else(|| f.get_function_body().map_or(Unknown, returned), literal),
        ),
        _ => None,
    }
}
