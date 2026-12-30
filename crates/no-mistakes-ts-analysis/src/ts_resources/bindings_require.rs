use super::bindings::{import_binding, Binding};
use oxc_ast::ast::{Argument, BindingPattern, Expression};
use std::collections::HashMap;

pub(super) fn require_module<'a>(expr: &'a Expression<'a>) -> Option<std::borrow::Cow<'a, str>> {
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    if !matches!(&call.callee, Expression::Identifier(id) if id.name == "require") {
        return None;
    }
    match call.arguments.first() {
        Some(Argument::StringLiteral(value)) => Some(no_mistakes_ts_facts::ast::js_literal(value)),
        _ => None,
    }
}

pub(super) fn require_module_or_promises<'a>(
    expr: &'a Expression<'a>,
) -> Option<std::borrow::Cow<'a, str>> {
    if let Some(module) = require_module(expr) {
        return Some(module);
    }
    let Expression::StaticMemberExpression(member) = expr else {
        return None;
    };
    if member.property.name != "promises" {
        return None;
    }
    match require_module(&member.object).as_deref() {
        Some("fs" | "node:fs") => Some(std::borrow::Cow::Borrowed("node:fs/promises")),
        _ => None,
    }
}

pub(super) fn require_member_binding(expr: &Expression<'_>) -> Option<Binding> {
    let Expression::StaticMemberExpression(member) = expr else {
        return None;
    };
    import_binding(
        &require_module_or_promises(&member.object)?,
        member.property.name.as_str(),
    )
}

pub(super) fn register_require_binding(
    pattern: &BindingPattern<'_>,
    module: &str,
    bindings: &mut HashMap<String, Binding>,
) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            if let Some(binding) = import_binding(module, "default") {
                bindings.insert(id.name.to_string(), binding);
            }
        }
        BindingPattern::ObjectPattern(object) => {
            for property in &object.properties {
                let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&property.key) else {
                    continue;
                };
                match &property.value {
                    BindingPattern::BindingIdentifier(id) => {
                        if let Some(binding) = import_binding(module, key.as_ref()) {
                            bindings.insert(id.name.to_string(), binding);
                        }
                    }
                    BindingPattern::ObjectPattern(inner)
                        if key.as_ref() == "promises" && matches!(module, "fs" | "node:fs") =>
                    {
                        for nested in &inner.properties {
                            let (Some(key), BindingPattern::BindingIdentifier(id)) = (
                                no_mistakes_ts_facts::ast::property_key_name(&nested.key),
                                &nested.value,
                            ) else {
                                continue;
                            };
                            if let Some(binding) = import_binding("node:fs/promises", key.as_ref())
                            {
                                bindings.insert(id.name.to_string(), binding);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}
