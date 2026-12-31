use super::resolve::FileResolveCtx;
use super::types::{CSharpCallKind, CSharpCallableDecl, CSharpInvocation};
use std::path::Path;
use tree_sitter::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Access {
    Public,
    Internal,
    Private,
    Protected,
    ProtectedInternal,
    PrivateProtected,
}

pub(super) fn in_interface(node: Node<'_>) -> bool {
    node.parent()
        .and_then(|p| p.parent())
        .is_some_and(|p| p.kind() == "interface_declaration")
}

pub(super) fn accessibility(node: Node<'_>, source: &str) -> Access {
    let mut cursor = node.walk();
    let mut protected = false;
    let mut access = None;
    for modifier in node
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "modifier")
    {
        match &source[modifier.byte_range()] {
            "public" => return Access::Public,
            "protected" => protected = true,
            "internal" => access = Some(Access::Internal),
            "private" => access = Some(Access::Private),
            _ => {}
        }
    }
    match (protected, access) {
        (true, Some(Access::Private)) => Access::PrivateProtected,
        (true, Some(Access::Internal)) => Access::ProtectedInternal,
        (true, _) => Access::Protected,
        (false, None) if in_interface(node) => Access::Public,
        (false, other) => other.unwrap_or(Access::Private),
    }
}

impl FileResolveCtx<'_> {
    pub(super) fn accessible(
        &self,
        path: &Path,
        decl: &CSharpCallableDecl,
        inv: &CSharpInvocation,
    ) -> Option<bool> {
        let same_project = self
            .file
            .shares_compilation(self.facts, self.facts.files.get(path)?);
        accessible_from(same_project, decl, inv)
    }
}

pub(super) fn accessible_from(
    same_project: bool,
    decl: &CSharpCallableDecl,
    inv: &CSharpInvocation,
) -> Option<bool> {
    let base = matches!(inv.kind, CSharpCallKind::Base { .. });
    // An implemented interface cannot supply a base implementation.
    if base && decl.in_interface {
        return None;
    }
    if decl.access == Access::Public {
        return Some(true);
    }
    let same_owner = same_project
        && inv.namespace == decl.namespace
        && inv
            .owner_type
            .as_ref()
            .zip(decl.owner_type.as_ref())
            .is_some_and(|(caller, owner)| {
                caller == owner
                    || caller
                        .strip_prefix(owner)
                        .is_some_and(|s| s.starts_with('.'))
            });
    if same_owner {
        return Some(true);
    }
    match decl.access {
        Access::Private => Some(false),
        Access::Internal if same_project => Some(true),
        Access::Protected if base => Some(true),
        Access::ProtectedInternal if same_project || base => Some(true),
        Access::PrivateProtected if same_project && base => Some(true),
        // Friend assemblies and derived receiver constraints require more facts.
        _ => None,
    }
}

pub(super) fn is_static(node: Node<'_>, source: &str) -> bool {
    has_modifier(node, source, "static")
}

pub(super) fn has_modifier(node: Node<'_>, source: &str, keyword: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .any(|n| n.kind() == "modifier" && &source[n.byte_range()] == keyword);
    found
}

pub(super) fn member_name(node: Node<'_>, source: &str, name: &str) -> String {
    if node.kind() == "constructor_declaration" {
        return if is_static(node, source) {
            ".cctor"
        } else {
            ".ctor"
        }
        .into();
    }
    // Explicit implementations are separate members, never ordinary overloads.
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "explicit_interface_specifier" {
            return format!("{}{name}", &source[child.byte_range()]);
        }
    }
    name.into()
}
