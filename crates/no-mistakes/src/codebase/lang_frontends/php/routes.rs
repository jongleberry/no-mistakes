use super::super::http_routes::{children, Mapping};
use super::LangFileFacts;
use tree_sitter::Node;
mod loaders;
mod strings;
mod traits;
pub(super) use loaders::{config_root, from_tree, yaml_file};
pub(super) type Details = (Vec<loaders::Load>, traits::Contributions);
pub(super) fn link(
    facts: &mut super::LangFactMap,
    declarations: &super::imports::Declarations,
    details: Vec<Details>,
    autoloads: &traits::Autoloads,
) {
    let (loads, uses) = details.into_iter().unzip();
    traits::link(facts, declarations, uses, autoloads);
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
        traits.record(class, body, source, file, prefixes);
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
                if matches!(node.kind(), "class_declaration" | "trait_declaration") {
                    route.gap_line = Some(line);
                }
                if node.kind() == "class_declaration" {
                    route.paths.push(String::new());
                }
            }
        } else {
            route.paths.push(String::new());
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
    let mut paths = Some(vec![(None, String::new())]);
    for (index, arg) in children(args).enumerate() {
        let key = arg
            .child_by_field_name("name")
            .map(|n| &source[n.byte_range()]);
        let val = children(arg).last()?;
        match (key, index) {
            (Some("path"), _) | (None, 0) => {
                paths = if val.kind() == "array_creation_expression" {
                    children(val)
                        .enumerate()
                        .map(|(index, item)| {
                            let mut parts = children(item);
                            let first = parts.next()?;
                            let (locale, value) = match parts.next() {
                                Some(value) => (strings::decode(first, source)?, value),
                                None => (index.to_string(), first),
                            };
                            Some((Some(locale), path_literal(value, source)?))
                        })
                        .collect()
                } else {
                    path_literal(val, source).map(|p| vec![(None, p)])
                };
            }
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
    let paths = paths.filter(|p| !p.is_empty())?;
    for (locale, path) in paths {
        let target = match locale {
            Some(key) => route.localized.entry(key).or_default(),
            None => &mut route.paths,
        };
        expand(&path, target);
    }
    Some(())
}

fn expand(path: &str, paths: &mut Vec<String>) {
    let mut current = path;
    loop {
        paths.push(current.replace("?}", "}"));
        let Some((base, segment)) = current.rsplit_once('/') else {
            break;
        };
        if !segment.starts_with('{') || !segment.ends_with("?}") {
            break;
        }
        current = base;
    }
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
    let path = strings::decode(node, source)?;
    static PARAM: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = PARAM.get_or_init(|| {
        regex::Regex::new(r"\{(\w+)(?::\w+)?(?:<[^>]*>)?(?:(\?)[^}]*)?\}")
            .expect("Symfony route parameter")
    });
    Some(re.replace_all(&path, "{$1$2}").into_owned())
}
