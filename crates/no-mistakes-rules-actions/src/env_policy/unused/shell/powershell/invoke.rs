use crate::env_policy::unused::ScopeScan;

pub(crate) fn scan_invocations(script: &str, scan: &mut ScopeScan) {
    let Some((tree, source)) = super::parse(script) else {
        return;
    };
    walk_commands(tree.root_node(), source.as_bytes(), scan);
}

fn walk_commands(node: tree_sitter::Node<'_>, source: &[u8], scan: &mut ScopeScan) {
    if node.kind() == "command" {
        inspect_command(node, source, scan);
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk_commands(child, source, scan);
    }
}

fn inspect_command(node: tree_sitter::Node<'_>, source: &[u8], scan: &mut ScopeScan) {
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
    let name = raw
        .trim_matches(['\'', '"'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(raw)
        .trim_end_matches(".exe")
        .to_ascii_lowercase();
    if name.ends_with(".ps1") || name.ends_with(".cmd") || name.ends_with(".bat") {
        scan.hide("invokes a PowerShell or batch script, which this check does not parse");
        return;
    }
    if matches!(name.as_str(), "pwsh" | "powershell") {
        scan.hide("invokes nested PowerShell code, which this check does not analyze");
        return;
    }
    if matches!(
        name.as_str(),
        "node" | "python" | "python3" | "ruby" | "perl" | "bash" | "sh"
    ) {
        scan.hide(format!(
            "invokes `{name}` from PowerShell, so the invoked code cannot be analyzed"
        ));
        return;
    }
    let subcommand = match name.as_str() {
        "npm" | "pnpm" | "yarn" | "bun" => Some("run"),
        "deno" => Some("task"),
        _ => None,
    };
    if subcommand.is_some_and(|expected| {
        node.child_by_field_name("command_elements")
            .is_some_and(|elements| {
                elements.utf8_text(source).is_ok_and(|text| {
                    text.split_whitespace().any(|word| {
                        word.trim_matches(['\'', '"'])
                            .eq_ignore_ascii_case(expected)
                    })
                })
            })
    }) {
        scan.hide(format!(
            "`{name}` may execute repository-defined scripts outside the analyzed run block"
        ));
    }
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
