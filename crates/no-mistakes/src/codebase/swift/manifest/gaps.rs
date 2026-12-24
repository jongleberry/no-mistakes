use super::arguments::literal_name;
use super::edits::Edit;
use super::helpers::Helpers;
use super::literal_helpers::LiteralHelpers;
use super::names::is_value_name;
use super::packages::local_packages;
use super::parser::target_calls;
use super::read::dependency_list;
use super::references::is_dependency;
use super::written::{is_written_out, reads_dependencies};
use std::collections::BTreeMap;
use tree_sitter::{Node, Tree};

/// A place in a manifest that can add targets, dependencies or local packages
/// the reader does not see.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ManifestGap {
    pub(crate) line: u32,
    pub(crate) message: String,
}

/// At most one gap for each line of `source`. `edits` turned it into `text`,
/// which has the syntax tree `tree`.
pub(super) fn find_gaps(
    root: Node<'_>,
    source: &str,
    helpers: &Helpers<'_>,
    edits: &[Edit],
    text: &str,
    tree: &Tree,
) -> Vec<ManifestGap> {
    let mut gaps = BTreeMap::new();
    let mut report = |offset: usize, message: String| {
        let line = source[..offset].matches('\n').count() as u32 + 1;
        gaps.entry(line).or_insert(message);
    };
    let calls: Vec<_> = edits.iter().filter(|edit| edit.is_call).collect();
    let mut literal = LiteralHelpers::new(helpers, source);
    for call in &calls {
        let name = source[call.range.clone()].split('(').next();
        let name = name.unwrap_or_default().trim();
        if !is_written_out(&call.text, &mut literal) && !literal.contains(name) {
            report(call.range.start, call_message(name));
        }
    }
    let in_helper = |offset: usize| {
        let mut declarations = helpers.declarations.iter();
        declarations.any(|(_, node)| node.byte_range().contains(&offset))
    };
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let start = node.start_byte();
        let name = &source[node.byte_range()];
        if is_value_name(node)
            && helpers.contains(name)
            && !in_helper(start)
            && !calls.iter().any(|call| call.range.contains(&start))
            && !literal.contains(name)
        {
            report(start, call_message(name));
        }
        if !in_helper(start) && adds_dependency(node, source) {
            report(start, target_message(true));
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    for call in target_calls(text) {
        let is_named = literal_name(call.body).is_some();
        let list = dependency_list(tree, text, call.body);
        if is_named && list.is_none_or(|list| reads_dependencies(list, text)) {
            continue;
        }
        let Some(start) = original_offset(edits, call.start) else {
            continue;
        };
        if !in_helper(start) && !is_dependency(root, source, start) {
            report(start, target_message(is_named));
        }
    }
    for package in local_packages(text) {
        let start = original_offset(edits, package.start);
        if let (Some(start), Some(message)) = (start, package.unread_message()) {
            report(start, message.to_string());
        }
    }
    let gap = |(line, message)| ManifestGap { line, message };
    gaps.into_iter().map(gap).collect()
}

/// Whether a statement changes the `dependencies` of a target that is declared
/// elsewhere: `package.targets[0].dependencies.append("Shim")` or `+= [...]`.
fn adds_dependency(node: Node<'_>, source: &str) -> bool {
    let text = |node: Node<'_>| &source[node.byte_range()];
    let Some(changed) = node.named_child(0).map(text) else {
        return false;
    };
    let list = match node.kind() {
        "assignment" => Some(changed),
        "call_expression" => changed
            .strip_suffix(".append")
            .or_else(|| changed.strip_suffix(".insert")),
        _ => None,
    };
    let owner = list.and_then(|list| list.trim_end().strip_suffix(".dependencies"));
    // The packages that the manifest uses, and a field of a type of its own.
    owner.is_some_and(|owner| {
        !["package", "self"].contains(&owner.trim_end()) && !text(node).contains(".package(")
    })
}

/// Where an offset of the expanded text is in the source. `None` in a helper
/// call, whose targets were checked as a whole.
fn original_offset(edits: &[Edit], offset: usize) -> Option<usize> {
    let mut moved = offset;
    for edit in edits {
        if moved < edit.range.start {
            break;
        }
        if moved < edit.range.start + edit.text.len() {
            return None;
        }
        moved = moved - edit.text.len() + edit.range.len();
    }
    Some(moved)
}

fn target_message(is_named: bool) -> String {
    let message = if is_named {
        "Some dependencies of this target cannot be read, so a change in them does not select its \
         tests. Write them in the `dependencies` list, with names that are string literals or \
         top-level `let` string constants."
    } else {
        "This target is left out because its name is not a string literal or a top-level `let` \
         string constant. Write the name as a literal."
    };
    message.to_string()
}

fn call_message(name: &str) -> String {
    format!(
        "The targets that `{}` adds here cannot be read completely. Pass string literals or \
         top-level `let` string constants to a top-level function that only returns `.target(...)` \
         or `.testTarget(...)` calls, or write the targets out.",
        name
    )
}
