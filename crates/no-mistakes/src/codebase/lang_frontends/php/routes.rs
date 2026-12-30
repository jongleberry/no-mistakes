use super::super::http_routes::{children, Mapping};
use super::LangFileFacts;
use tree_sitter::Node;
mod loaders;
pub(super) use loaders::{collect, link};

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

pub(super) fn attributes(root: Node<'_>, source: &str, file: &mut LangFileFacts) {
    for class in children(root) {
        if class.kind() == "namespace_definition" {
            if let Some(body) = class.child_by_field_name("body") {
                attributes(body, source, file);
            }
        }
        if class.kind() != "class_declaration" {
            continue;
        }
        let Some(body) = class.child_by_field_name("body") else {
            continue;
        };
        let prefixes = mappings(class, source, file);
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
            if parse(args, source, &mut route).is_none() {
                file.route_diagnostics
                    .push((line, "Symfony route path or methods are not literal".into()));
                route.paths.clear();
            }
        }
        result.push(route);
    }
    result
}

fn parse(args: Node<'_>, source: &str, route: &mut Mapping) -> Option<()> {
    let mut path = "";
    for (index, arg) in children(args).enumerate() {
        let key = arg
            .child_by_field_name("name")
            .map(|n| &source[n.byte_range()]);
        let val = children(arg).last()?;
        match (key, index) {
            (Some("path"), _) | (None, 0) => path = literal(val, source)?,
            (Some("methods"), _) | (None, 6) => {
                if val.kind() == "array_creation_expression" {
                    for item in children(val) {
                        route
                            .methods
                            .push(literal(children(item).last()?, source)?.to_ascii_uppercase());
                    }
                } else {
                    route
                        .methods
                        .push(literal(val, source)?.to_ascii_uppercase());
                }
            }
            _ => {}
        }
    }
    // Symfony removes the controller argument binding from {slug:post}.
    static BINDING: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = BINDING.get_or_init(|| regex::Regex::new(r"\{(\w+):\w+\}").expect("route binding"));
    route.paths.push(re.replace_all(path, "{$1}").into_owned());
    Some(())
}
