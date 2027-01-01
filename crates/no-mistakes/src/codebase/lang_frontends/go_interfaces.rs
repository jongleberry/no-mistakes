#[path = "go_interface_matches.rs"]
mod matching;
#[path = "go_interface_parse.rs"]
mod parse;
#[path = "go_retention.rs"]
mod retention;
#[path = "go_retention_embed.rs"]
mod retention_embed;
#[path = "go_retention_resolve.rs"]
mod retention_resolve;
#[path = "go_retention_sort.rs"]
mod retention_sort;
pub(crate) use matching::matches;
use parse::{
    inline_interface_methods, interface_method_names, method, primitive, receiver, record_embeds,
};
pub(crate) use retention::contracts;
#[path = "go_aliases.rs"]
mod aliases;
pub(crate) use aliases::normalize;

use std::collections::BTreeSet;
use tree_sitter::{Node, Tree};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum EmbedTarget {
    Local(String),
    Qualified(String, String),
    Opaque,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[doc(hidden)]
pub struct Types {
    package: String,
    sort_calls: Vec<retention_sort::SortArg>,
    concrete: Vec<String>,
    embeds: Vec<(String, EmbedTarget)>,
    underlying: Vec<(String, EmbedTarget)>,
    generic_owners: BTreeSet<String>,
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

fn record_method(facts: &mut Types, node: Node<'_>, source: &str) {
    if let Some((owner, generic)) = receiver(node, source) {
        if generic {
            facts.generic_owners.insert(owner.clone());
        }
        if let Some(sig) = method(node, source) {
            facts.methods.push((owner, sig));
            return;
        }
    }
    if let Some(name) = node.child_by_field_name("name") {
        facts.opaque_methods.push(text(name, source).into());
    }
}

fn record_type_spec(facts: &mut Types, spec: Node<'_>, source: &str) -> Option<()> {
    let name = text(spec.child_by_field_name("name")?, source);
    let ty = spec.child_by_field_name("type")?;
    let generic = spec.child_by_field_name("type_parameters").is_some();
    let alias = spec.kind() == "type_alias";
    if alias || primitive(name) {
        let target = (alias && !generic && ty.kind() == "type_identifier")
            .then(|| text(ty, source).to_owned());
        facts.bindings.push((name.into(), target));
    }
    if ty.kind() == "struct_type" {
        record_embeds(name, ty, source, &mut facts.embeds);
    } else {
        // Aliases preserve methods, defined types preserve embedded fields.
        // Use both only as possible promotion paths, never as proven method sets.
        let target = parse::embed_target(ty, source);
        if target != EmbedTarget::Opaque {
            facts.underlying.push((name.into(), target));
        }
    }
    if generic || alias {
        if generic && !alias {
            facts.generic_owners.insert(name.into());
        }
        if ty.kind() == "interface_type" {
            facts.unsupported_interfaces.push(format!(
                "could not analyze requirements of Go interface {name} at line {}",
                spec.start_position().row + 1
            ));
            facts
                .opaque_requirements
                .extend(interface_method_names(ty, source));
        }
        return Some(());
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
                Some(set) if !set.is_empty() => facts.interfaces.push((detail, set)),
                Some(_) => {}
                None => {
                    facts.unsupported_interfaces.push(detail);
                    facts
                        .opaque_requirements
                        .extend(interface_method_names(ty, source));
                }
            }
        }
        "struct_type" | "type_identifier" | "slice_type" | "array_type" | "map_type"
        | "channel_type" | "function_type" => {
            facts.concrete.push(name.into());
        }
        _ => {}
    }
    Some(())
}

pub(crate) fn extract(tree: &Tree, source: &str) -> Option<Types> {
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }
    let mut facts = Types {
        sort_calls: retention_sort::sort_calls(root, source),
        ..Types::default()
    };
    for node in children(root) {
        match node.kind() {
            "package_clause" => facts.package = text(node.named_child(0)?, source).into(),
            "method_declaration" => record_method(&mut facts, node, source),
            "type_declaration" => {
                for spec in children(node) {
                    record_type_spec(&mut facts, spec, source)?;
                }
            }
            _ => {}
        }
    }
    inline_interface_methods(root, source, &mut facts.opaque_requirements);
    facts.opaque_requirements.sort();
    facts.opaque_requirements.dedup();
    (!facts.package.is_empty()).then_some(facts)
}
