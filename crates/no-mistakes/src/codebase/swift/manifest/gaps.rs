use super::arguments::literal_name;
use super::edits::Edit;
use super::helpers::{return_type, Helpers};
use super::literal_helpers::LiteralHelpers;
use super::names::is_value_name;
use super::parser::target_calls;
use super::written::is_written_out;
use std::collections::BTreeMap;
use tree_sitter::Node;

/// A place in a manifest that can add targets the reader does not see.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ManifestGap {
    pub(crate) line: u32,
    pub(crate) message: String,
}

/// At most one gap for each line of `source`. `edits` turned it into `text`.
pub(super) fn find_gaps(
    root: Node<'_>,
    source: &str,
    helpers: &Helpers<'_>,
    edits: &[Edit],
    text: &str,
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
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    for call in target_calls(text) {
        if literal_name(call.body).is_some() {
            continue;
        }
        let Some(start) = original_offset(edits, call.start) else {
            continue;
        };
        if !in_helper(start) && !is_dependency(root, source, start) {
            report(start, target_message());
        }
    }
    let gap = |(line, message)| ManifestGap { line, message };
    gaps.into_iter().map(gap).collect()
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

/// Whether `.target(name:)` at `offset` names a dependency of a target.
fn is_dependency(root: Node<'_>, source: &str, offset: usize) -> bool {
    let mut next = root.descendant_for_byte_range(offset, offset + 1);
    let before = source[..offset].rsplit(|part: char| !part.is_alphanumeric());
    let owner = before.take(1).next().unwrap_or_default();
    if next.is_some_and(|node| is_dependency_type(owner, node, source)) {
        return true;
    }
    while let Some(node) = next {
        let text = |child: Node<'_>| &source[child.byte_range()];
        let label = node.child_by_field_name("name").map(text);
        let mut cursor = node.walk();
        let found = match node.kind() {
            "value_argument" => label == Some("dependencies"),
            "function_declaration" => is_dependency_type(return_type(node, source), node, source),
            "property_declaration" => node.named_children(&mut cursor).any(|child| {
                child.kind() == "type_annotation" && is_dependency_type(text(child), node, source)
            }),
            // `{ (name: String) -> Target.Dependency in ... }`, not its parameters.
            "lambda_literal" => node.child_by_field_name("type").is_some_and(|declared| {
                text(declared).contains("->") && is_dependency_type(text(declared), node, source)
            }),
            // `target.dependencies.append(...)` and `target.dependencies += [...]`.
            "call_expression" | "assignment" => node.named_child(0).is_some_and(|changed| {
                let changed = text(changed);
                let list = changed.strip_suffix(".append").unwrap_or(changed);
                list.to_ascii_lowercase().ends_with("dependencies")
                    || is_dependency_list(list, root, source)
            }),
            _ => false,
        };
        if found {
            return true;
        }
        next = node.parent();
    }
    false
}

/// Whether every variable called `name` is declared as a list of dependencies.
fn is_dependency_list(name: &str, root: Node<'_>, source: &str) -> bool {
    let mut is_declared = false;
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let mut cursor = node.walk();
        if node.kind() == "property_declaration" {
            let text = &source[node.byte_range()];
            let mut parts = node.named_children(&mut cursor);
            if parts.any(|part| part.kind() == "pattern" && &source[part.byte_range()] == name) {
                // `var shared: [Target.Dependency] = []` or `= [Target.Dependency]()`.
                if !text.contains("[Target.Dependency]") {
                    return false;
                }
                is_declared = true;
            }
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    is_declared
}

/// Whether a type is a dependency, or returns one: parameters come before the
/// last `->`. `Self` is the type around `node`.
fn is_dependency_type(name: &str, node: Node<'_>, source: &str) -> bool {
    let returned = name.rsplit("->").next().unwrap_or(name);
    let mut words = returned.split(|part: char| !part.is_alphanumeric());
    returned.contains("Dependency")
        || (words.any(|word| word == "Self")
            && std::iter::successors(Some(node), |node| node.parent())
                .find(|node| node.kind() == "class_declaration")
                .and_then(|around| around.child_by_field_name("name"))
                .is_some_and(|around| source[around.byte_range()].contains("Dependency")))
}

fn target_message() -> String {
    "This target is left out because its name is not a string literal or a top-level `let` \
     string constant. Write the name as a literal."
        .to_string()
}

fn call_message(name: &str) -> String {
    format!(
        "The targets that `{}` adds here cannot be read completely. Pass string literals or \
         top-level `let` string constants to a top-level function that only returns `.target(...)` \
         or `.testTarget(...)` calls, or write the targets out.",
        name
    )
}
