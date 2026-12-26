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
    let mut ordered = Vec::new();
    let mut visited = std::collections::BTreeSet::new();
    for item in &object.properties {
        if let ObjectPropertyKind::ObjectProperty(property) = item {
            let key = static_property_key_name(&property.key)?;
            if key == "output" && !property.key.is_computed() {
                // Static export cannot serve redirects or rewrites. Only
                // standalone is a known server mode here.
                if !visited.insert(key.to_string())
                    || !matches!(unwrap_ts_wrappers(&property.value), Expression::StringLiteral(value) if value.value == "standalone")
                {
                    return None;
                }
                continue;
            }
            if property.key.is_computed()
                || !matches!(
                    key.as_ref(),
                    "reactStrictMode"
                        | "poweredByHeader"
                        | "compress"
                        | "images"
                        | "typescript"
                        | "productionBrowserSourceMaps"
                        | "devIndicators"
                        | "generateEtags"
                        | "logging"
                        | "compiler"
                )
            {
                return None;
            }
            continue;
        }
        let ObjectPropertyKind::MethodProperty(method) = item else {
            return None;
        };
        let key = static_property_key_name(&method.key)?;
        if !visited.insert(key.to_string())
            || method.key.is_computed()
            || method.kind != ObjectMethodKind::Method
        {
            return None;
        }
        // Response headers do not choose the page that receives a request.
        if key == "headers" {
            continue;
        }
        if !matches!(key.as_ref(), "redirects" | "rewrites") {
            return None;
        }
        let Value::Array(rules) =
            Evaluator::literals_only().function(&method.value, &Environment::new())
        else {
            return None;
        };
        let redirect = key.as_ref() == "redirects";
        ordered.extend(rules.iter().map(|rule| Rule::read(rule, redirect)));
    }
    // Redirects run before rewrites regardless of the method declaration order.
    ordered.sort_by_key(|rule| !rule.redirect);
    let mut mappings = Mappings::new();
    for (index, rule) in ordered.iter().enumerate() {
        let (Some(source), Some(destination)) = (&rule.source, &rule.destination) else {
            continue;
        };
        if !literal_path(source) || !literal_path(destination) {
            continue;
        }
        let source = crate::matcher::reference_path(source);
        let destination = crate::matcher::reference_path(destination);
        // An earlier rule can shadow the source. A second hop can change
        // the destination, so exclude only the aliases involved in a chain.
        if ordered[..index]
            .iter()
            .any(|prior| prior.could_match(source))
            || ordered.iter().any(|next| next.could_match(destination))
        {
            continue;
        }
        mappings.insert(
            source.to_ascii_lowercase(),
            (destination.to_owned(), rule.redirect),
        );
    }
    Some(mappings)
}

struct Rule {
    source: Option<String>,
    destination: Option<String>,
    redirect: bool,
}

impl Rule {
    fn read(rule: &Value, redirect: bool) -> Self {
        let mut result = Self {
            source: None,
            destination: None,
            redirect,
        };
        if let Value::Object(fields, true, _) = rule {
            if let Some((Value::String(source), _)) = fields.get("source") {
                result.source = Some(source.clone());
            }
            if fields
                .keys()
                .all(|key| matches!(key.as_str(), "source" | "destination" | "permanent"))
            {
                if let Some((Value::String(destination), _)) = fields.get("destination") {
                    result.destination = Some(destination.clone());
                }
            }
        }
        result
    }

    fn could_match(&self, path: &str) -> bool {
        let Some(pattern) = &self.source else {
            return true;
        };
        if literal_path(pattern) {
            return crate::matcher::reference_path(pattern).eq_ignore_ascii_case(path);
        }
        // Only complete literal segments before the pattern can prove
        // disjointness. An optional capture can consume zero segments.
        let mut segments = path.split('/');
        for part in pattern.split('/') {
            if !part.bytes().all(literal_byte) {
                return true;
            }
            if !segments
                .next()
                .is_some_and(|segment| part.eq_ignore_ascii_case(segment))
            {
                return false;
            }
        }
        true
    }
}

fn literal_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')
}

fn literal_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.contains("//")
        && path.bytes().all(|c| c == b'/' || literal_byte(c))
}
