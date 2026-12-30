use super::super::http_routes::{children, Mapping};
use super::LangFileFacts;
use tree_sitter::Node;
mod loaders;
mod traits;
pub(super) use loaders::collect;
pub(super) fn link(
    facts: &mut super::LangFactMap,
    details: Vec<(Vec<loaders::Load>, traits::Contributions)>,
) {
    let (loads, uses) = details.into_iter().unzip();
    traits::link(facts, uses);
    loaders::link(facts, loads);
}

fn literal<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    let raw = &source[node.byte_range()];
    if !matches!(node.kind(), "string" | "encapsed_string")
        || raw.contains(['\\', '$'])
        || raw.len() < 2
    {
        return None;
    }
    raw.get(1..raw.len() - 1)
}

pub(super) fn attributes(
    root: Node<'_>,
    source: &str,
    file: &mut LangFileFacts,
    traits: &mut traits::Contributions,
) {
    for class in children(root) {
        if class.kind() == "namespace_definition" {
            if let Some(body) = class.child_by_field_name("body") {
                attributes(body, source, file, traits);
            }
        }
        if !matches!(class.kind(), "class_declaration" | "trait_declaration") {
            continue;
        }
        let Some(body) = class.child_by_field_name("body") else {
            continue;
        };
        let prefixes = mappings(class, source, file);
        traits.record(class, body, source, file, &prefixes);
        if class.kind() == "trait_declaration" {
            continue;
        }
        let empty = Mapping {
            paths: vec![String::new()],
            ..Default::default()
        };
        for method in children(body).filter(|n| n.kind() == "method_declaration") {
            let Some(name) = method.child_by_field_name("name") else {
                continue;
            };
            let handler = &source[name.byte_range()];
            let routes = mappings(method, source, file);
            if handler == "__invoke" && routes.is_empty() {
                let controller = class
                    .child_by_field_name("name")
                    .map_or(handler, |n| &source[n.byte_range()]);
                for prefix in &prefixes {
                    prefix.emit(&empty, controller, file);
                }
            }
            for route in routes {
                if prefixes.is_empty() {
                    route.emit(&empty, handler, file);
                }
                for prefix in &prefixes {
                    route.emit(prefix, handler, file);
                }
            }
        }
    }
}

fn mappings(node: Node<'_>, source: &str, file: &mut LangFileFacts) -> Vec<Mapping> {
    let Some(attrs) = node.child_by_field_name("attributes") else {
        return vec![];
    };
    let mut result = vec![];
    for attr in children(attrs).flat_map(children) {
        let Some(name) = children(attr).next() else {
            continue;
        };
        if source[name.byte_range()].rsplit('\\').next() != Some("Route") {
            continue;
        }
        let line = attr.start_position().row + 1;
        let mut route = Mapping {
            line,
            ..Default::default()
        };
        if let Some(args) = attr.child_by_field_name("parameters") {
            if parse(args, source, &mut route, file).is_none() {
                file.route_diagnostics
                    .push((line, "Symfony route path is unresolved".into()));
                if node.kind() == "class_declaration" {
                    route.paths.push(String::new());
                }
            }
        }
        result.push(route);
    }
    result
}

fn parse(
    args: Node<'_>,
    source: &str,
    route: &mut Mapping,
    file: &mut LangFileFacts,
) -> Option<()> {
    let mut path = Some(String::new());
    for (index, arg) in children(args).enumerate() {
        let key = arg
            .child_by_field_name("name")
            .map(|n| &source[n.byte_range()]);
        let val = children(arg).last()?;
        match (key, index) {
            (Some("path"), _) | (None, 0) => path = path_literal(val, source),
            (Some("methods"), _) | (None, 6) => {
                route.methods = methods(val, source).unwrap_or_else(|| {
                    file.route_diagnostics.push((
                        route.line,
                        "Symfony route methods are unresolved. Matching all HTTP methods.".into(),
                    ));
                    vec!["*".into()]
                });
            }
            _ => {}
        }
    }
    // A trailing default accepts both the complete and shortened URL.
    // Materialize both before the reporter treats '?' as a query delimiter.
    let path = path?;
    let mut current = path.as_str();
    loop {
        route.paths.push(current.replace("?}", "}"));
        let Some((base, segment)) = current.rsplit_once('/') else {
            break;
        };
        if !segment.starts_with('{') || !segment.ends_with("?}") {
            break;
        }
        current = base;
    }
    Some(())
}

fn methods(val: Node<'_>, source: &str) -> Option<Vec<String>> {
    let verb = |v: Node<'_>| {
        if let Some(name) = literal(v, source) {
            return Some(name.to_ascii_uppercase());
        }
        let raw = source[v.byte_range()].rsplit('\\').next()?;
        let name = raw.strip_prefix("Request::METHOD_")?;
        matches!(
            name,
            "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "OPTIONS" | "HEAD" | "TRACE" | "CONNECT"
        )
        .then(|| name.to_owned())
    };
    if val.kind() == "array_creation_expression" {
        children(val)
            .map(|item| verb(children(item).last()?))
            .collect()
    } else {
        Some(vec![verb(val)?])
    }
}

fn path_literal(node: Node<'_>, source: &str) -> Option<String> {
    let raw = &source[node.byte_range()];
    let path = match node.kind() {
        // PHP single quotes preserve every other backslash, including regex escapes.
        "string" => raw
            .strip_prefix('\'')?
            .strip_suffix('\'')?
            .replace(r"\'", "'")
            .replace(r"\\", r"\"),
        "encapsed_string" if !raw.contains('$') => serde_json::from_str(raw).ok()?,
        _ => return None,
    };
    static PARAM: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = PARAM.get_or_init(|| {
        regex::Regex::new(r"\{(\w+)(?::\w+)?(?:<[^>]*>)?(?:(\?)[^}]*)?\}")
            .expect("Symfony route parameter")
    });
    Some(re.replace_all(&path, "{$1$2}").into_owned())
}
