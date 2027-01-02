use super::member_signatures::{extract_signature, is_public_member, MemberDecl};
use super::type_identity::type_declaration;
use super::visibility::{has_modifier, is_accessible};
use crate::codebase::native_contracts::TypePart;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

type Owners = BTreeMap<String, BTreeSet<usize>>;

/// Symbol reports describe the whole file. Only cross-file resolution needs
/// the enclosing partial types and the private names they can see.
#[derive(Debug, Clone, Default)]
pub(crate) struct Visibility {
    // None denotes a method type parameter, which may be inferred from an argument.
    pub(crate) factory_returns: Vec<(String, String, bool, Option<String>)>,
    pub(crate) factory_reads: Vec<(String, String, bool, String, Vec<String>)>,
    pub(crate) global_aliases: Vec<(String, String)>,
    pub(crate) fields: Vec<(usize, String, String)>,
    pub(crate) reads: Vec<(usize, String, String)>,
    pub(crate) inferred: BTreeSet<(String, String)>,
    pub(crate) retained: BTreeSet<(String, String)>,
    pub(crate) contracts: Vec<TypePart>,
    // Indices into contracts, so a namesake in a sibling type cannot hide a base.
    pub(crate) member_decls: BTreeMap<String, Vec<MemberDecl>>,
    pub(crate) overrides: BTreeSet<String>,
    pub(crate) local_uses: BTreeSet<String>,
    // The walk visits a container before its children. Share its qualified
    // identity across all private declarations using its source offset.
    pub(crate) parts: BTreeMap<usize, String>,
    pub(crate) types: Owners,
    pub(crate) members: Owners,
}

impl Visibility {
    pub(super) fn part(&mut self, node: Node<'_>, source: &str, type_model: bool) {
        let identity = identity(node, source);
        let partial = has_modifier(node, source, "partial");
        if partial {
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
                        if !matches!(member.kind(), "method_declaration" | "property_declaration") {
                            continue;
                        }
                        let Some(name) = member.child_by_field_name("name") else {
                            continue;
                        };
                        let name = source[name.byte_range()].trim_start_matches('@');
                        if type_model && is_accessible(member, source) {
                            self.member_decls.entry(name.to_owned()).or_default().push(
                                MemberDecl {
                                    contract_index: self.contracts.len(),
                                    public: is_public_member(member, source, part.contract),
                                    is_override: has_modifier(member, source, "override"),
                                    signature: extract_signature(member, source),
                                },
                            );
                        }
                        if part.contract || has_modifier(member, source, "public") {
                            part.members.push(name.to_owned());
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

fn identity(node: Node<'_>, source: &str) -> String {
    type_declaration(node, source)
        .map(|declaration| declaration.identity)
        .unwrap_or_default()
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
