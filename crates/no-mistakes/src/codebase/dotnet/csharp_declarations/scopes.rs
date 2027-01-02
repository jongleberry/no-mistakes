use super::{has_modifier, Node};
use crate::codebase::dotnet::csharp_namespaces::qualified_name;
use crate::codebase::native_contracts::TypePart;
use std::collections::{BTreeMap, BTreeSet};

type Owners = BTreeMap<String, BTreeSet<usize>>;

/// Symbol reports describe the whole file. Only cross-file resolution needs
/// the enclosing partial types and the private names they can see.
#[derive(Debug, Clone, Default)]
pub(crate) struct Visibility {
    // None denotes a method type parameter, which may be inferred from an argument.
    pub(crate) factory_returns: Vec<(String, String, bool, Option<String>)>,
    pub(crate) factory_reads: Vec<(String, String, bool, String, Vec<String>)>,
    pub(crate) fields: Vec<super::fields::PartialField>,
    pub(crate) reads: Vec<super::fields::PartialRead>,
    pub(crate) member_identities: BTreeMap<String, Vec<super::fields::MemberOwner>>,
    pub(crate) inferred: BTreeSet<(String, String)>,
    pub(crate) retained: BTreeSet<(String, String)>,
    pub(crate) contracts: Vec<TypePart>,
    pub(crate) overrides: BTreeSet<String>,
    pub(crate) local_uses: BTreeSet<String>,
    // The walk visits a container before its children. Share its qualified
    // identity across all private declarations using its source offset.
    pub(crate) parts: BTreeMap<usize, String>,
    pub(crate) types: Owners,
    pub(crate) members: Owners,
}

impl Visibility {
    pub(super) fn part(&mut self, node: Node<'_>, source: &str) {
        let identity = identity(node, source);
        if has_modifier(node, source, "partial") {
            self.parts.insert(node.start_byte(), identity.clone());
        }
        let mut part = TypePart {
            identity,
            contract: node.kind() == "interface_declaration",
            ..Default::default()
        };
        for child in node.named_children(&mut node.walk()) {
            match child.kind() {
                "base_list" => {
                    for base in child.named_children(&mut child.walk()) {
                        if base.kind() != "comment" {
                            part.bases.push(base_identity(base, source));
                        }
                    }
                }
                "declaration_list" => {
                    for member in child.named_children(&mut child.walk()) {
                        if matches!(member.kind(), "method_declaration" | "property_declaration")
                            && (part.contract || has_modifier(member, source, "public"))
                        {
                            if let Some(name) = member.child_by_field_name("name") {
                                part.members.push(
                                    source[name.byte_range()].trim_start_matches('@').to_owned(),
                                );
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.contracts.push(part);
    }

    pub(super) fn record(
        &mut self,
        name: &str,
        is_type: bool,
        owner: Option<usize>,
        already_recorded: bool,
    ) {
        let index = if is_type {
            &mut self.types
        } else {
            &mut self.members
        };
        if let Some(owner) = owner {
            // Records distinguish kinds, but visibility groups all types together
            // and all members together. A prior name missing from this category's
            // private index has a visible declaration. Later visible names remove it.
            if !already_recorded || index.contains_key(name) {
                let parts = index.entry(name.to_owned()).or_default();
                if self.parts.contains_key(&owner) {
                    parts.insert(owner);
                }
            }
        } else if !index.is_empty() {
            index.remove(name);
        }
    }
}

// Normalize block and file-scoped namespaces. A generic type and a
// non-generic type with the same name are distinct containers.
pub(super) fn identity(node: Node<'_>, source: &str) -> String {
    let mut parts = Vec::new();
    let mut current = Some(node);
    while let Some(item) = current {
        current = item.parent();
        match item.kind() {
            "class_declaration"
            | "struct_declaration"
            | "interface_declaration"
            | "record_declaration" => {
                let Some(name) = item.child_by_field_name("name") else {
                    continue;
                };
                let mut cursor = item.walk();
                let arity = item
                    .named_children(&mut cursor)
                    .find(|n| n.kind() == "type_parameter_list")
                    .map_or(0, |list| {
                        let mut cursor = list.walk();
                        let count = list
                            .named_children(&mut cursor)
                            .filter(|param| param.kind() == "type_parameter")
                            .count();
                        count
                    });
                parts.push(format!(
                    "{}`{arity}",
                    source[name.byte_range()].trim_start_matches('@')
                ));
            }
            "namespace_declaration" => {
                if let Some(name) = qualified_name(item.child_by_field_name("name"), source) {
                    parts.push(name);
                }
            }
            "compilation_unit" => {
                let mut cursor = item.walk();
                let namespace = item
                    .named_children(&mut cursor)
                    .find(|n| n.kind() == "file_scoped_namespace_declaration");
                if let Some(name) = qualified_name(
                    namespace.and_then(|n| n.child_by_field_name("name")),
                    source,
                ) {
                    parts.push(name);
                }
            }
            _ => {}
        }
    }
    parts.reverse();
    parts.join(".")
}

fn base_identity(node: Node<'_>, source: &str) -> String {
    let name = node.child_by_field_name("name").unwrap_or(node);
    let (stem, arity) = if name.kind() == "generic_name" {
        let args = name
            .named_children(&mut name.walk())
            .find(|n| n.kind() == "type_argument_list");
        (
            name.named_child(0).unwrap_or(name),
            args.map_or(0, |n| n.named_child_count()),
        )
    } else {
        (name, 0)
    };
    format!(
        "{}`{arity}",
        source[node.start_byte()..stem.end_byte()]
            .trim_start_matches("global::")
            .trim_start_matches('@')
    )
}
