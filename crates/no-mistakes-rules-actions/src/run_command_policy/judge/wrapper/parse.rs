use super::super::operands::{bash_tree, descend};
use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use tree_sitter::Tree;

/// The script as the grammar should read it, and its tree.
///
/// GitHub substitutes `${{ }}` before Bash reads the script, so only the
/// grammar sees the byte-aligned mask. The grammar also reads `! { ...; }` as
/// a command named `{`; negation does not change what runs, so that `!` is
/// blanked.
pub(super) fn parse(text: &str) -> Option<(String, Tree)> {
    let masked = mask_github_expressions(text)?;
    let tree = bash_tree(&masked)?;
    let mut negations = Vec::new();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        let name = node.child_by_field_name("name");
        if name.is_some_and(|name| &masked[name.byte_range()] == "{") {
            let negation = node.prev_sibling().filter(|sibling| sibling.kind() == "!");
            negations.extend(negation.map(|sibling| sibling.start_byte()));
        }
        descend(node, &mut pending);
    }
    if negations.is_empty() {
        return Some((text.to_string(), tree));
    }
    let (mut text, mut masked) = (text.to_string(), masked.to_string());
    for at in negations {
        text.replace_range(at..=at, " ");
        masked.replace_range(at..=at, " ");
    }
    Some((text, bash_tree(&masked)?))
}
