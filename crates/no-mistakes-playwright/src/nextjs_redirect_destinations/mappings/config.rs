use super::{Environment, Evaluator, Phase, Rule, Value};
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectMethodKind, ObjectPropertyKind, Program};

pub(super) fn rules(program: &Program<'_>) -> Option<(String, Vec<Rule>)> {
    let object = super::export::exported(program)?;
    // A static config without routing keys has nothing to diagnose.
    if object.properties.iter().all(|item| {
        let key = match item {
            ObjectPropertyKind::ObjectProperty(prop) => &prop.key,
            ObjectPropertyKind::MethodProperty(method) => &method.key,
            _ => return false,
        };
        !key.is_computed()
            && static_property_key_name(key).is_some_and(|key| {
                !matches!(
                    key.as_ref(),
                    "redirects" | "rewrites" | "basePath" | "__proto__"
                )
            })
    }) {
        return Some(Default::default());
    }
    let mut mount = String::new();
    let mut ordered = Vec::new();
    let mut visited = std::collections::BTreeSet::new();
    for item in &object.properties {
        let (key, method, value) = match item {
            ObjectPropertyKind::ObjectProperty(prop) => {
                (&prop.key, None, Some(unwrap_ts_wrappers(&prop.value)))
            }
            ObjectPropertyKind::MethodProperty(method)
                if method.kind == ObjectMethodKind::Method =>
            {
                (&method.key, Some(&method.value), None)
            }
            _ => return None,
        };
        let name = static_property_key_name(key)?;
        if key.is_computed() || !visited.insert(name.to_string()) {
            return None;
        }
        match name.as_ref() {
            "basePath" => {
                let Expression::StringLiteral(path) = value? else {
                    return None;
                };
                mount = no_mistakes_ts_facts::ast::js_literal(path).into_owned();
                if !mount.is_empty() && (!super::literal_path(&mount) || mount.ends_with('/')) {
                    return None;
                }
                continue;
            }
            "output" if matches!(value,Some(Expression::StringLiteral(s)) if s.value == "standalone") => {
                continue
            }
            "headers"
            | "reactStrictMode"
            | "poweredByHeader"
            | "compress"
            | "images"
            | "typescript"
            | "productionBrowserSourceMaps"
            | "devIndicators"
            | "generateEtags"
            | "logging"
            | "compiler"
            | "trailingSlash"
            | "swcMinify"
            | "transpilePackages"
            | "experimental" => continue,
            "redirects" | "rewrites" => (),
            _ => return None,
        }
        let mut eval = Evaluator::literals_only();
        let env = Environment::new();
        let result = match (method, value) {
            (Some(f), _) if !f.generator => eval.function(f, &env),
            (_, Some(Expression::ArrowFunctionExpression(f))) => eval.arrow(f, &env, 0),
            (_, Some(Expression::FunctionExpression(f))) if !f.generator => eval.function(f, &env),
            _ => return None,
        };
        let redirect = name == "redirects";
        match result {
            Value::Array(values) => append(
                &mut ordered,
                &values,
                if redirect {
                    Phase::Redirect
                } else {
                    Phase::After
                },
            ),
            Value::Object(groups, true, _) if !redirect => {
                for (key, (value, _)) in groups.iter() {
                    let phase = match key.as_str() {
                        "beforeFiles" => Phase::Before,
                        "afterFiles" => Phase::After,
                        "fallback" => Phase::Fallback,
                        _ => return None,
                    };
                    let Value::Array(values) = value else {
                        return None;
                    };
                    append(&mut ordered, values, phase);
                }
            }
            _ => return None,
        }
    }
    ordered.sort_by_key(|rule| rule.phase);
    for rule in &mut ordered {
        rule.prepare(&mount);
    }
    Some((mount, ordered))
}

fn append(ordered: &mut Vec<Rule>, values: &[Value], phase: Phase) {
    ordered.extend(values.iter().map(|rule| Rule::read(rule, phase)));
}
