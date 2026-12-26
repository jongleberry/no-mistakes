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
}

pub(super) fn accessibility(node: Node<'_>, source: &str) -> Access {
    let mut cursor = node.walk();
    let mut access = None;
    for modifier in node
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "modifier")
    {
        match &source[modifier.byte_range()] {
            "public" => return Access::Public,
            "protected" => return Access::Protected,
            "internal" => access = Some(Access::Internal),
            "private" => access = Some(Access::Private),
            _ => {}
        }
    }
    access.unwrap_or_else(|| {
        if node
            .parent()
            .and_then(|p| p.parent())
            .is_some_and(|p| p.kind() == "interface_declaration")
        {
            Access::Public
        } else {
            Access::Private
        }
    })
}

impl FileResolveCtx<'_> {
    pub(super) fn accessible(
        &self,
        path: &Path,
        decl: &CSharpCallableDecl,
        inv: &CSharpInvocation,
    ) -> Option<bool> {
        if decl.access == Access::Public {
            return Some(true);
        }
        let same_project = self.file.project == self.facts.files.get(path)?.project;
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
            Access::Protected if matches!(inv.kind, CSharpCallKind::Base { .. }) => Some(true),
            // Friend assemblies and derived receiver constraints require more facts.
            _ => None,
        }
    }
}
