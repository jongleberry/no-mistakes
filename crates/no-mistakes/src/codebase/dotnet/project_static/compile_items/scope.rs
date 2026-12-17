use super::{attribute, Node};
// An item in a Target runs only at execution time. Choose branches (including
// Otherwise) and conditional imports cannot establish definite removals.
pub(super) fn inside_target(item: Node<'_, '_>) -> bool {
    item.ancestors()
        .any(|node| node.tag_name().name().eq_ignore_ascii_case("Target"))
}

pub(super) fn uncertain_scope(item: Node<'_, '_>) -> bool {
    item.ancestors().any(|node| {
        attribute(node, "Condition").is_some()
            || ["Target", "Choose"]
                .iter()
                .any(|tag| node.tag_name().name().eq_ignore_ascii_case(tag))
    })
}

pub(super) fn sdk_path(value: &str) -> String {
    let path = crate::codebase::dotnet::resolve_msbuild_path(std::path::Path::new(""), value);
    no_mistakes_invocation::RepoPath::slash_portable_display(&path).to_ascii_lowercase()
}
