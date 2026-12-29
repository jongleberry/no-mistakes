use super::{Base, Inherit, Replace, SuiteOptions, Unknown, UnknownBase};
use oxc_ast::ast::{
    Expression, FormalParameters, Function, FunctionBody, ObjectExpression, ObjectPropertyKind,
    Statement,
};

pub type KeyStatus<'a> = dyn Fn(&Expression<'_>, bool) -> Option<bool> + 'a;

pub fn literal(value: &Expression<'_>, keys: &KeyStatus<'_>) -> SuiteOptions {
    match value.get_inner_expression() {
        Expression::NullLiteral(_) => SuiteOptions::Nullish,
        Expression::BooleanLiteral(flag) if !flag.value => SuiteOptions::False,
        Expression::Identifier(id) if id.name == "undefined" => SuiteOptions::Nullish,
        Expression::ObjectExpression(object) => object_options(object, keys, literal_base, |arg| {
            if let Expression::ComputedMemberExpression(member) = arg.get_inner_expression() {
                if keys(&member.object, true) == Some(true) {
                    return Inherit;
                }
            }
            literal(arg, keys)
        }),
        _ => Unknown,
    }
}

fn literal_base(value: &Expression<'_>) -> SuiteOptions {
    match value.get_inner_expression() {
        Expression::StringLiteral(s) => s.value.as_str().map_or(Unknown, |s| Base(s.to_owned())),
        _ => UnknownBase,
    }
}

pub(super) fn object_options(
    object: &ObjectExpression<'_>,
    keys: &KeyStatus<'_>,
    base: impl Fn(&Expression<'_>) -> SuiteOptions,
    spread: impl Fn(&Expression<'_>) -> SuiteOptions,
) -> SuiteOptions {
    let mut result = Inherit;
    let mut ambiguous = false;
    let mut has_spread = false;
    for entry in &object.properties {
        let prop = match entry {
            ObjectPropertyKind::SpreadProperty(item) => {
                has_spread = true;
                match spread(&item.argument) {
                    Inherit | SuiteOptions::Nullish | SuiteOptions::False => {}
                    Replace => return Replace,
                    SuiteOptions::Ambiguous => ambiguous = true,
                    other if result == Inherit => result = other,
                    other => result = super::combine(result, other, false),
                }
                continue;
            }
            ObjectPropertyKind::ObjectProperty(prop) => prop,
            _ => return Unknown,
        };
        let Some(key) = no_mistakes_ts_facts::syntax_helpers::static_property_key_name(&prop.key)
        else {
            if prop.key.as_expression().and_then(|key| keys(key, false)) != Some(true) {
                ambiguous = true;
            }
            continue;
        };
        if key == "baseURL" {
            // A final explicit base wins over another base, including
            // Playwright device presets. It cannot prove that an unreadable
            // earlier spread kept the project page.
            let next = base(&prop.value);
            let previous = std::mem::replace(&mut result, Inherit);
            result = match previous {
                Inherit | Base(_) | UnknownBase | SuiteOptions::InitialBase(_) => next,
                unreadable => super::combine(unreadable, next, false),
            };
        } else if crate::playwright_urls::overrides_project_page(&key) {
            return Replace;
        }
    }
    // A base can override another base, but cannot restore a replaced page.
    match result {
        // An unknown key could replace the page, but the literal base
        // remains a planning candidate when the key is unrelated.
        Base(_)
        | SuiteOptions::Imported(_)
        | SuiteOptions::Combined { .. }
        | SuiteOptions::Fallback(..)
            if ambiguous && has_spread =>
        {
            super::combine(result, SuiteOptions::Ambiguous, false)
        }
        _ if ambiguous => SuiteOptions::Ambiguous,
        // The spread may evaluate to false or undefined. The object
        // containing it is always truthy when used as a fallback operand.
        SuiteOptions::Combined {
            conditional: true, ..
        }
        | SuiteOptions::Fallback(..) => super::combine(Inherit, result, false),
        _ => result,
    }
}

fn scoped<'s>(
    params: &'s FormalParameters<'_>,
    keys: &'s KeyStatus<'_>,
) -> impl Fn(&Expression<'_>, bool) -> Option<bool> + 's {
    let names: Vec<_> = params
        .items
        .iter()
        .map(|p| &p.pattern)
        .chain(params.rest.iter().map(|p| &p.rest.argument))
        .flat_map(|p| p.get_binding_identifiers())
        .map(|id| id.name.to_string())
        .collect();
    move |value, devices| {
        if let Expression::Identifier(id) = value.get_inner_expression() {
            if names.iter().any(|name| name == id.name.as_str()) {
                return None;
            }
        }
        keys(value, devices)
    }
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
    if function.generator {
        return Unknown;
    }
    let keys = &scoped(&function.params, keys);
    let result = function
        .body
        .as_deref()
        .map_or(Unknown, |body| returned(body, keys));
    factory_result(result, function.r#async)
}

fn factory_result(result: SuiteOptions, asynchronous: bool) -> SuiteOptions {
    if asynchronous {
        SuiteOptions::Promise(Box::new(result))
    } else {
        result
    }
}

pub fn factory_options(value: &Expression<'_>, keys: &KeyStatus<'_>) -> Option<SuiteOptions> {
    match value.get_inner_expression() {
        Expression::FunctionExpression(f) => Some(function_options(f, keys)),
        Expression::ArrowFunctionExpression(f) => {
            let keys = &scoped(&f.params, keys);
            let result = f.get_expression().map_or_else(
                || {
                    f.get_function_body()
                        .map_or(Unknown, |body| returned(body, keys))
                },
                |value| literal(value, keys),
            );
            Some(factory_result(result, f.r#async))
        }
        _ => None,
    }
}
