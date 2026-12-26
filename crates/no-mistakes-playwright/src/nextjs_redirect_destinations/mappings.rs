//! Exact local destinations of unconditionally returned Next config rules.
use super::static_values::{Environment, Evaluator, Value};
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectMethodKind, ObjectPropertyKind, Program, Statement};
use std::collections::BTreeMap;

pub type Mappings = BTreeMap<String, (String, bool)>;

pub fn collect(program: &Program<'_>) -> Mappings {
    from_default_export(program).unwrap_or_default()
}

fn from_default_export(program: &Program<'_>) -> Option<Mappings> {
    let expr = program.body.iter().find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => export.declaration.as_expression(),
        _ => None,
    })?;
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let mut mappings = Mappings::new();
    let mut visited = std::collections::BTreeSet::new();
    for item in &object.properties {
        if let ObjectPropertyKind::ObjectProperty(property) = item {
            let key = static_property_key_name(&property.key)?;
            if property.key.is_computed()
                || !matches!(key.as_ref(), "reactStrictMode" | "poweredByHeader")
            {
                return None;
            }
            continue;
        }
        let ObjectPropertyKind::MethodProperty(method) = item else {
            return None;
        };
        let key = static_property_key_name(&method.key)?;
        if !matches!(key.as_ref(), "redirects" | "rewrites")
            || !visited.insert(key.to_string())
            || method.key.is_computed()
            || method.kind != ObjectMethodKind::Method
        {
            return None;
        }
        let Value::Array(rules) =
            Evaluator::literals_only().function(&method.value, &Environment::new())
        else {
            return None;
        };
        for rule in rules.iter() {
            let Value::Object(fields, true, _) = rule else {
                return None;
            };
            if fields
                .keys()
                .any(|name| !matches!(name.as_str(), "source" | "destination" | "permanent"))
            {
                return None;
            }
            let (Value::String(source), _) = fields.get("source")? else {
                return None;
            };
            let (Value::String(destination), _) = fields.get("destination")? else {
                return None;
            };
            if !literal_path(source)
                || !literal_path(destination)
                || mappings
                    .insert(
                        crate::matcher::reference_path(source).to_owned(),
                        (
                            crate::matcher::reference_path(destination).to_owned(),
                            key.as_ref() == "redirects",
                        ),
                    )
                    .is_some()
            {
                return None;
            }
        }
    }
    if mappings
        .values()
        .any(|(dest, _)| mappings.contains_key(dest))
    {
        return None;
    }
    Some(mappings)
}

fn literal_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.contains("//")
        && path
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'/' | b'-' | b'_'))
}
