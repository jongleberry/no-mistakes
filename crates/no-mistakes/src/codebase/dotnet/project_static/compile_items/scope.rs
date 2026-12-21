use super::{attribute, Node};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    Active,
    Uncertain,
    Disabled,
}

// An item in a Target runs only at execution time. Choose branches (including
// Otherwise) and conditional imports cannot establish definite removals.
pub(super) fn inside_target(item: Node<'_, '_>) -> bool {
    item.ancestors()
        .any(|node| node.tag_name().name().eq_ignore_ascii_case("Target"))
}

pub(super) fn classify_scope(item: Node<'_, '_>) -> Scope {
    let mut uncertain = false;
    for node in item.ancestors() {
        if let Some(condition) = attribute(node, "Condition") {
            if condition.trim().eq_ignore_ascii_case("false") {
                return Scope::Disabled;
            }
            uncertain = true;
        } else if ["Target", "Choose"]
            .iter()
            .any(|tag| node.tag_name().name().eq_ignore_ascii_case(tag))
        {
            uncertain = true;
        }
    }
    if uncertain {
        Scope::Uncertain
    } else {
        Scope::Active
    }
}

pub(super) fn sdk_path(value: &str) -> String {
    let path = crate::codebase::dotnet::resolve_msbuild_path(std::path::Path::new(""), value);
    no_mistakes_invocation::RepoPath::slash_portable_display(&path).to_ascii_lowercase()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "scope_tests.rs"]
mod tests;
