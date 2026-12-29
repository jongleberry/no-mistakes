#[path = "go_interface_matches.rs"]
mod matching;
#[path = "go_retention.rs"]
mod retention;
pub(crate) use matching::matches;
pub(crate) use retention::contracts;
#[path = "go_aliases.rs"]
mod aliases;
pub(crate) use aliases::normalize;

use tree_sitter::{Node, Tree};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Types {
    package: String,
    sort_calls: Vec<Option<String>>,
    concrete: Vec<String>,
    pub(crate) unsupported_interfaces: Vec<String>,
    interfaces: Vec<(String, Vec<Method>)>,
    methods: Vec<(String, Method)>,
    opaque_requirements: Vec<String>,
    opaque_methods: Vec<String>,
    bindings: Vec<(String, Option<String>)>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct Method {
    name: String,
    parameters: Vec<String>,
    results: Vec<String>,
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.named_children(&mut node.walk())
        .filter(|n| !n.is_extra())
        .collect()
}

fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    &source[node.byte_range()]
}

fn primitive(name: &str) -> bool {
    matches!(
        name,
        "bool"
            | "string"
            | "int"
            | "int8"
            | "int16"
            | "int32"
            | "int64"
            | "uint"
            | "uint8"
            | "uint16"
            | "uint32"
            | "uint64"
            | "uintptr"
            | "float32"
            | "float64"
            | "complex64"
            | "complex128"
            | "byte"
            | "rune"
            | "error"
    )
}

fn types(node: Node<'_>, source: &str) -> Option<Vec<String>> {
    if node.kind() == "type_identifier" {
        let name = text(node, source);
        return Some(vec![name.to_owned()]);
    }
    if node.kind() != "parameter_list" {
        return None;
    }
    let mut result = Vec::new();
    for param in children(node) {
        if param.kind() != "parameter_declaration" {
            return None;
        }
        let ty = param.child_by_field_name("type")?;
        let name = text(ty, source);
        if ty.kind() != "type_identifier" {
            return None;
        }
        let count = param
            .children_by_field_name("name", &mut param.walk())
            .count()
            .max(1);
        result.extend(std::iter::repeat_n(name.to_owned(), count));
    }
    Some(result)
}

fn method(node: Node<'_>, source: &str) -> Option<Method> {
    let name = text(node.child_by_field_name("name")?, source);
    if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
        return None;
    }
    Some(Method {
        name: name.into(),
        parameters: types(node.child_by_field_name("parameters")?, source)?,
        results: match node.child_by_field_name("result") {
            Some(n) => types(n, source)?,
            None => vec![],
        },
    })
}

fn receiver(node: Node<'_>, source: &str) -> Option<String> {
    let list = node.child_by_field_name("receiver")?;
    let mut ty = children(list).first()?.child_by_field_name("type")?;
    if ty.kind() == "pointer_type" {
        ty = ty.named_child(0)?;
    }
    (ty.kind() == "type_identifier").then(|| text(ty, source).to_owned())
}

pub(crate) fn extract(tree: &Tree, source: &str) -> Option<Types> {
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }
    let mut facts = Types {
        sort_calls: retention::sort_calls(root, source),
        ..Types::default()
    };
    for node in children(root) {
        match node.kind() {
            "package_clause" => facts.package = text(node.named_child(0)?, source).into(),
            "method_declaration" => {
                if let (Some(owner), Some(sig)) = (receiver(node, source), method(node, source)) {
                    facts.methods.push((owner, sig));
                } else if let Some(name) = node.child_by_field_name("name") {
                    facts.opaque_methods.push(text(name, source).into());
                }
            }
            "type_declaration" => {
                for spec in children(node) {
                    let name = text(spec.child_by_field_name("name")?, source);
                    let ty = spec.child_by_field_name("type")?;
                    let generic = spec.child_by_field_name("type_parameters").is_some();
                    let alias = spec.kind() == "type_alias";
                    if alias || primitive(name) {
                        let target = (alias && !generic && ty.kind() == "type_identifier")
                            .then(|| text(ty, source).to_owned());
                        facts.bindings.push((name.into(), target));
                    }
                    if generic || alias {
                        continue;
                    }
                    match ty.kind() {
                        "interface_type" => {
                            let methods = children(ty)
                                .into_iter()
                                .map(|n| method(n, source))
                                .collect::<Option<Vec<_>>>();
                            let detail = format!(
                                "could not analyze requirements of Go interface {name} at line {}",
                                spec.start_position().row + 1
                            );
                            match methods {
                                Some(set) if !set.is_empty() => {
                                    facts.interfaces.push((detail, set));
                                }
                                Some(_) => {}
                                None => {
                                    facts.unsupported_interfaces.push(detail);
                                    facts.opaque_requirements.extend(
                                        children(ty)
                                            .into_iter()
                                            .filter_map(|n| retention::field(n, "name", source))
                                            .map(str::to_owned),
                                    );
                                }
                            }
                        }
                        "struct_type" | "type_identifier" | "slice_type" | "array_type"
                        | "map_type" | "channel_type" | "function_type" => {
                            facts.concrete.push(name.into());
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    (!facts.package.is_empty()).then_some(facts)
}
