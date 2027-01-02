use super::scopes::{identity, Visibility};
use super::{has_modifier, Node};

#[derive(Debug, Clone)]
pub(crate) struct PartialField {
    pub owner_offset: usize,
    pub name: String,
    pub type_id: String,
    pub global_qualified: bool,
    pub is_static: bool,
    pub conditional: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct PartialRead {
    pub owner_offset: usize,
    pub receiver: String,
    pub member: String,
    pub in_static: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct MemberOwner {
    pub identity: String,
    pub private_part: Option<String>,
    pub internal_only: bool,
}

impl Visibility {
    pub(super) fn record_member_owner(
        &mut self,
        node: Node<'_>,
        name: &str,
        hidden: Option<usize>,
        source: &str,
    ) {
        let Some(enclosing) = enclosing_type_node(node) else {
            return;
        };
        let private_part = if let Some(offset) = hidden {
            let Some(part_id) = self.parts.get(&offset) else {
                // Private nested type inside a non-partial outer type is
                // inaccessible from every other file.
                return;
            };
            Some(part_id.clone())
        } else {
            None
        };
        let in_interface = enclosing.kind() == "interface_declaration";
        let mut internal_only = !in_interface
            && !has_modifier(node, source, "public")
            && !has_modifier(node, source, "protected");
        let mut cur = Some(enclosing);
        while let Some(ty) = cur {
            if is_type_node(ty.kind())
                && !has_modifier(ty, source, "partial")
                && !has_modifier(ty, source, "public")
                && !has_modifier(ty, source, "protected")
            {
                internal_only = true;
            }
            cur = ty.parent();
        }
        self.member_identities
            .entry(name.to_owned())
            .or_default()
            .push(MemberOwner {
                identity: identity(enclosing, source),
                private_part,
                internal_only,
            });
    }
}

pub(in crate::codebase::dotnet) fn type_identity(
    node: Node<'_>,
    source: &str,
) -> Option<(String, bool)> {
    match node.kind() {
        "nullable_type" => node
            .named_children(&mut node.walk())
            .find(|c| !c.is_extra())
            .and_then(|c| type_identity(c, source)),
        "alias_qualified_name" => {
            let alias = node.child_by_field_name("alias")?;
            if source[alias.byte_range()].trim() != "global" {
                return None;
            }
            let name = node.child_by_field_name("name")?;
            let (id, _) = type_identity(name, source)?;
            Some((id, true))
        }
        "qualified_name" => {
            let qualifier = node.child_by_field_name("qualifier")?;
            let name = node.child_by_field_name("name")?;
            let (prefix, global) = qualifier_prefix(qualifier, source)?;
            let last = final_segment(name, source)?;
            Some((format!("{prefix}.{last}"), global))
        }
        "generic_name" | "identifier" => final_segment(node, source).map(|id| (id, false)),
        _ => None,
    }
}

fn qualifier_prefix(node: Node<'_>, source: &str) -> Option<(String, bool)> {
    match node.kind() {
        "alias_qualified_name" => {
            let alias = node.child_by_field_name("alias")?;
            if source[alias.byte_range()].trim() != "global" {
                return None;
            }
            let name = node.child_by_field_name("name")?;
            let (id, _) = qualifier_prefix(name, source)?;
            Some((id, true))
        }
        "qualified_name" => {
            let q = node.child_by_field_name("qualifier")?;
            let n = node.child_by_field_name("name")?;
            let (prefix, global) = qualifier_prefix(q, source)?;
            let seg = qualifier_prefix(n, source)?.0;
            Some((format!("{prefix}.{seg}"), global))
        }
        "generic_name" => final_segment(node, source).map(|s| (s, false)),
        "identifier" => {
            let ident = source[node.byte_range()].trim_start_matches('@');
            (!ident.is_empty() && ident != "var").then(|| (ident.to_owned(), false))
        }
        _ => None,
    }
}

fn final_segment(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => {
            let ident = source[node.byte_range()].trim_start_matches('@');
            (!ident.is_empty() && ident != "var").then(|| format!("{ident}`0"))
        }
        "generic_name" => {
            let stem = node
                .named_children(&mut node.walk())
                .find(|c| c.kind() == "identifier")?;
            let arity = node
                .named_children(&mut node.walk())
                .find(|c| c.kind() == "type_argument_list")
                .map_or(0, |list| list.named_child_count());
            let ident = source[stem.byte_range()].trim_start_matches('@');
            (!ident.is_empty()).then(|| format!("{ident}`{arity}"))
        }
        _ => None,
    }
}

fn enclosing_type_node(mut node: Node<'_>) -> Option<Node<'_>> {
    while let Some(parent) = node.parent() {
        if is_type_node(parent.kind()) {
            return Some(parent);
        }
        node = parent;
    }
    None
}

fn is_type_node(kind: &str) -> bool {
    matches!(
        kind,
        "class_declaration" | "struct_declaration" | "interface_declaration" | "record_declaration"
    )
}
