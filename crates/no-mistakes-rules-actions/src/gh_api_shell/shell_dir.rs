//! Working-directory state and syntax-error location helpers for `gh_api_shell`.

pub(super) use crate::docker_build_secrets::shell_invoke::{DirState, InvokedScript};
use tree_sitter::Node;

pub(super) fn step_dir(dir: &mut DirState, target: &str) {
    *dir = dir.clone().step(target);
}

pub(super) fn first_error_row(node: Node<'_>) -> Option<usize> {
    if node.is_error() || node.is_missing() {
        return Some(node.start_position().row);
    }
    let mut cursor = node.walk();
    let row = node
        .children(&mut cursor)
        .filter(|c| c.has_error())
        .find_map(first_error_row);
    row
}
