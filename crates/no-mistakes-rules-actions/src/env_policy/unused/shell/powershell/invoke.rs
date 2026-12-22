use crate::env_policy::unused::ScopeScan;
use std::collections::BTreeSet;

const VISIBLE_CMDLETS: &[&str] = &[
    "cat",
    "cd",
    "clear-host",
    "cls",
    "copy",
    "copy-item",
    "cp",
    "del",
    "dir",
    "echo",
    "erase",
    "foreach-object",
    "gc",
    "gci",
    "get-childitem",
    "get-content",
    "get-item",
    "get-location",
    "join-path",
    "ls",
    "measure-object",
    "mkdir",
    "move",
    "move-item",
    "mv",
    "new-item",
    "out-default",
    "out-file",
    "out-null",
    "pwd",
    "rd",
    "remove-item",
    "resolve-path",
    "rm",
    "rmdir",
    "select-object",
    "select-string",
    "set-item",
    "set-location",
    "sleep",
    "sort-object",
    "split-path",
    "start-sleep",
    "test-path",
    "type",
    "where-object",
    "write-debug",
    "write-error",
    "write-host",
    "write-information",
    "write-output",
    "write-verbose",
    "write-warning",
];

pub(crate) fn scan_invocations(script: &str, scan: &mut ScopeScan) {
    let Some((tree, source)) = super::parse(script) else {
        return;
    };
    let mut functions = BTreeSet::new();
    collect_functions(tree.root_node(), source.as_bytes(), &mut functions);
    walk_commands(tree.root_node(), source.as_bytes(), scan, &functions);
}

fn collect_functions(node: tree_sitter::Node<'_>, source: &[u8], out: &mut BTreeSet<String>) {
    if node.kind() == "function_statement" {
        if let Some(name) = node.child_by_field_name("name") {
            if let Ok(text) = name.utf8_text(source) {
                out.insert(text.to_ascii_lowercase());
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_functions(child, source, out);
    }
}

fn walk_commands(
    node: tree_sitter::Node<'_>,
    source: &[u8],
    scan: &mut ScopeScan,
    functions: &BTreeSet<String>,
) {
    if node.kind() == "command" {
        inspect_command(node, source, scan, functions);
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk_commands(child, source, scan, functions);
    }
}

fn inspect_command(
    node: tree_sitter::Node<'_>,
    source: &[u8],
    scan: &mut ScopeScan,
    functions: &BTreeSet<String>,
) {
    let Some(name_node) = node.child_by_field_name("command_name") else {
        scan.hide("uses a PowerShell command whose name cannot be identified");
        return;
    };
    let Some(name_node) = literal_name(name_node) else {
        scan.hide("uses a dynamic PowerShell command, so invoked scripts cannot be identified");
        return;
    };
    let Ok(raw) = name_node.utf8_text(source) else {
        scan.hide("uses a PowerShell command whose name cannot be identified");
        return;
    };
    if has_dynamic_part(name_node) || raw.contains('$') {
        scan.hide("uses a dynamic PowerShell command, so invoked scripts cannot be identified");
        return;
    }
    if node.named_children(&mut node.walk()).any(|child| {
        child.kind() == "command_invokation_operator" && child.utf8_text(source) == Ok(".")
    }) {
        scan.hide("dot-sources PowerShell code, whose environment reads cannot be analyzed");
        return;
    }
    let name = raw.trim_matches(['\'', '"']).to_ascii_lowercase();
    if name.ends_with(".ps1") || name.ends_with(".cmd") || name.ends_with(".bat") {
        scan.hide("invokes a PowerShell or batch script, which this check does not parse");
        return;
    }
    if matches!(name.as_str(), "pwsh" | "powershell") {
        scan.hide("invokes nested PowerShell code, which this check does not analyze");
        return;
    }
    // A path names a program, however much its file name looks like a cmdlet.
    let by_name = !name.contains(['/', '\\']);
    if by_name && (functions.contains(&name) || VISIBLE_CMDLETS.contains(&name.as_str())) {
        return;
    }
    scan.hide(format!(
        "runs `{name}`, which may read environment variables outside visible code"
    ));
}

fn has_dynamic_part(node: tree_sitter::Node<'_>) -> bool {
    if matches!(node.kind(), "variable" | "sub_expression") {
        return true;
    }
    let mut cursor = node.walk();
    let dynamic = node.named_children(&mut cursor).any(has_dynamic_part);
    dynamic
}

fn literal_name(node: tree_sitter::Node<'_>) -> Option<tree_sitter::Node<'_>> {
    if node.kind() == "command_name" {
        return Some(node);
    }
    if node.kind() != "command_name_expr" || node.named_child_count() != 1 {
        return None;
    }
    let child = node.named_child(0)?;
    matches!(child.kind(), "command_name" | "path_command_name").then_some(child)
}
