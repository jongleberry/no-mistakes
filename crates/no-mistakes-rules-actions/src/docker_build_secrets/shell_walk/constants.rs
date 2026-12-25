mod script_dir;
mod script_path;

pub(in super::super) use script_dir::ResolvedDir;
pub(crate) use script_dir::ScriptOrigin;
pub(super) use script_path::script_path;

use script_dir::{cd_target_arg, eval_dir_expr};
use std::collections::BTreeMap;
use tree_sitter::Node;

enum AssignStep {
    NotAssignment,
    Continue,
    Stop,
}

// A variable is usable only in the straight-line prefix of the script.
// Stop at commands with unknown side effects (including read, eval, source,
// functions and compound statements). Count even later writes for uniqueness.
pub(in super::super) fn directory(
    root: Node<'_>,
    script: &str,
    origin: Option<ScriptOrigin<'_>>,
) -> Option<(usize, ResolvedDir)> {
    if !script.contains("cd") || !script.contains('$') {
        return None;
    }
    let mut values = BTreeMap::new();
    for node in root.named_children(&mut root.walk()) {
        if node.kind() == "comment" {
            continue;
        }
        if node.next_sibling().is_some_and(|next| next.kind() == "&") {
            return None;
        }
        match step_assignment(root, node, script, &mut values, origin) {
            AssignStep::Continue => continue,
            AssignStep::Stop => return None,
            AssignStep::NotAssignment => {}
        }
        if matches!(
            &script[node.byte_range()],
            "set -e" | "set -eu" | "set -euo pipefail" | "set -o pipefail"
        ) {
            continue;
        }
        let command = first_command(root, node, script, &mut values, origin)?;
        let arg = cd_target_arg(command, script)?;
        let resolved = eval_dir_expr(arg, script, &values, origin)?;
        return Some((command.start_byte(), resolved));
    }
    None
}

// Follow only the successful left operands in an AND chain.
fn first_command<'a, 'b>(
    root: Node<'a>,
    mut node: Node<'a>,
    script: &'b str,
    values: &mut BTreeMap<&'b str, ResolvedDir>,
    origin: Option<ScriptOrigin<'_>>,
) -> Option<Node<'a>> {
    let mut right = Vec::new();
    while node.kind() == "list" && node.child(1)?.kind() == "&&" {
        right.push(node.child(2)?);
        node = node.child(0)?;
    }
    loop {
        match step_assignment(root, node, script, values, origin) {
            AssignStep::Continue => node = right.pop()?,
            AssignStep::Stop => return None,
            AssignStep::NotAssignment => break,
        }
    }
    (node.kind() == "command").then_some(node)
}

fn step_assignment<'a>(
    root: Node<'_>,
    node: Node<'_>,
    script: &'a str,
    values: &mut BTreeMap<&'a str, ResolvedDir>,
    origin: Option<ScriptOrigin<'_>>,
) -> AssignStep {
    if node.kind() != "variable_assignment" {
        return AssignStep::NotAssignment;
    }
    let Some(name) = node.child_by_field_name("name") else {
        return AssignStep::Continue;
    };
    let key = &script[name.byte_range()];
    if key == "CDPATH" {
        return AssignStep::Stop;
    }
    if name.kind() != "variable_name" {
        return AssignStep::Continue;
    }
    let Some(value) = node.child_by_field_name("value") else {
        return AssignStep::Continue;
    };
    if &script[name.end_byte()..value.start_byte()] != "=" || !unique(root, script, key) {
        return AssignStep::Continue;
    }
    if let Some(resolved) = eval_dir_expr(value, script, values, origin) {
        values.insert(key, resolved);
    }
    AssignStep::Continue
}

fn unique(root: Node<'_>, script: &str, key: &str) -> bool {
    let mut seen = false;
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "variable_assignment"
            && node
                .child_by_field_name("name")
                .is_some_and(|name| &script[name.byte_range()] == key)
        {
            if seen {
                return false;
            }
            seen = true;
        }
        stack.extend(node.named_children(&mut node.walk()));
    }
    seen
}

pub(super) fn step_cd(
    directory: &Option<(usize, ResolvedDir)>,
    node: Node<'_>,
    dir: super::DirState,
    raw: &str,
) -> super::DirState {
    match directory
        .as_ref()
        .filter(|(at, _)| *at == node.start_byte())
    {
        Some((_, r)) => dir.step_resolved(r),
        None => dir.step(raw),
    }
}
