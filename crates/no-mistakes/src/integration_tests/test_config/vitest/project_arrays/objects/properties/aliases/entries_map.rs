use super::Ctx;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::vitest::project_arrays::objects::config_root::is_global;
use oxc_ast::ast::{
    ArrayPatternElement, ArrowFunctionBody, BindingPattern, Expression, FunctionBody,
    ObjectPropertyKind, Statement,
};

/// Matches `Object.entries(map).map(([find, replacement]) => ({ find, replacement }))`
/// (or the equivalent non-async, non-generator `function` expression) over a global `Object`.
pub(super) fn object_entries_map_arg<'a>(
    expr: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> Option<&'a Expression<'a>> {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    if call.optional || call.arguments.len() != 1 {
        return None;
    }
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.optional || member.property.name != "map" {
        return None;
    }
    if !is_identity_entry_mapper(call.arguments[0].as_expression()?) {
        return None;
    }
    let Expression::CallExpression(entries_call) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    if entries_call.optional || entries_call.arguments.len() != 1 {
        return None;
    }
    let Expression::StaticMemberExpression(entries_member) =
        unwrap_ts_wrappers(&entries_call.callee)
    else {
        return None;
    };
    if entries_member.optional
        || entries_member.property.name != "entries"
        || !entries_member.object.is_specific_id("Object")
        || !is_global("Object", ctx)
    {
        return None;
    }
    entries_call.arguments[0].as_expression()
}

fn is_identity_entry_mapper(cb: &Expression<'_>) -> bool {
    let (params, returned) = match unwrap_ts_wrappers(cb) {
        Expression::ArrowFunctionExpression(arrow) => {
            if arrow.r#async {
                return false;
            }
            let returned = match &arrow.body {
                ArrowFunctionBody::FunctionBody(body) => single_return(body),
                body => Some(body.to_expression()),
            };
            (&arrow.params, returned)
        }
        Expression::FunctionExpression(func) => {
            if func.r#async || func.generator {
                return false;
            }
            let returned = func.body.as_deref().and_then(single_return);
            (&func.params, returned)
        }
        _ => return false,
    };
    let Some(returned) = returned else {
        return false;
    };
    if params.rest.is_some() || params.items.len() != 1 {
        return false;
    }
    let BindingPattern::ArrayPattern(arr) = &params.items[0].pattern else {
        return false;
    };
    if arr.rest.is_some() {
        return false;
    }
    let [ArrayPatternElement::BindingIdentifier(key), ArrayPatternElement::BindingIdentifier(val)] =
        arr.elements.as_slice()
    else {
        return false;
    };
    if key.name == val.name {
        return false;
    }
    is_find_replacement_object(returned, key.name.as_str(), val.name.as_str())
}

fn single_return<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    let [Statement::ReturnStatement(stmt)] = body.statements.as_slice() else {
        return None;
    };
    stmt.argument.as_ref()
}

fn is_find_replacement_object(expr: &Expression<'_>, find_id: &str, repl_id: &str) -> bool {
    let Expression::ObjectExpression(obj) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    if obj.properties.len() != 2 {
        return false;
    }
    let mut saw_find = false;
    let mut saw_repl = false;
    for prop in &obj.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return false;
        };
        let Some(name) = prop.key.static_name() else {
            return false;
        };
        let Expression::Identifier(id) = unwrap_ts_wrappers(&prop.value) else {
            return false;
        };
        match name.as_str() {
            Some("find") if id.name == find_id => saw_find = true,
            Some("replacement") if id.name == repl_id => saw_repl = true,
            _ => return false,
        }
    }
    saw_find && saw_repl
}
