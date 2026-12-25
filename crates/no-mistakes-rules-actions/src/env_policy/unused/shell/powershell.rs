use crate::env_policy::unused::ScopeScan;

mod invoke;
pub(crate) use invoke::scan_invocations;

pub(crate) fn scan_powershell_script(script: &str, scan: &mut ScopeScan) {
    scan_powershell(script, scan, true);
}

/// Scans PowerShell environment reads without treating parse errors as opaque.
/// Used when the runner operating system is unknown and the script may be bash.
pub(crate) fn scan_powershell_script_lenient(script: &str, scan: &mut ScopeScan) {
    scan_powershell(script, scan, false);
}

fn scan_powershell(script: &str, scan: &mut ScopeScan, strict: bool) {
    let Some((tree, source)) = parse(script) else {
        if strict {
            scan.hide("PowerShell syntax cannot be parsed completely, so environment readers cannot be proven absent");
        }
        return;
    };
    let root = tree.root_node();
    if strict && root.has_error() && has_non_comment_child(root) {
        scan.hide("PowerShell syntax cannot be parsed completely, so environment readers cannot be proven absent");
    }
    walk_variables(root, source.as_bytes(), scan);
    if reads_whole_environment(&source.to_ascii_lowercase()) {
        scan.hide("reads the PowerShell environment as a whole or by a computed name, so environment readers cannot be proven absent");
    }
}

/// `Env:` alone or with a wildcard, `GetEnvironmentVariables`, and
/// `GetEnvironmentVariable` without a literal name. Literal names need no
/// parsing: the mention check sees them.
fn reads_whole_environment(script: &str) -> bool {
    let drive = script.match_indices("env:").any(|(at, _)| {
        let before = script[..at].chars().next_back();
        if before.is_some_and(|ch| ch.is_alphanumeric() || matches!(ch, '$' | '{' | '_' | '-')) {
            return false;
        }
        let rest = script[at + 4..].trim_start_matches(['\\', '/']);
        let name = rest
            .chars()
            .take_while(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '-')
            .count();
        name == 0 || matches!(rest.chars().nth(name), Some('*' | '?' | '[' | '$'))
    });
    drive
        || script
            .match_indices("getenvironmentvariable")
            .any(|(at, found)| !literal_argument(&script[at + found.len()..]))
}

fn literal_argument(call: &str) -> bool {
    let Some(argument) = call.trim_start().strip_prefix('(') else {
        return false;
    };
    let mut chars = argument.trim_start().chars();
    let Some(quote @ ('"' | '\'')) = chars.next() else {
        return false;
    };
    let Some((name, after)) = chars.as_str().split_once(quote) else {
        return false;
    };
    (quote == '\'' || !name.contains('$')) && after.trim_start().starts_with([')', ','])
}

pub(super) fn parse(script: &str) -> Option<(tree_sitter::Tree, std::borrow::Cow<'_, str>)> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_powershell::LANGUAGE.into())
        .ok()?;
    let normalized = normalize_path_invocations(script);
    let tree = parser.parse(normalized.as_ref(), None)?;
    Some((tree, normalized))
}

fn normalize_path_invocations(script: &str) -> std::borrow::Cow<'_, str> {
    if !script.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("./") || trimmed.starts_with(".\\")
    }) {
        return std::borrow::Cow::Borrowed(script);
    }
    std::borrow::Cow::Owned(
        script
            .lines()
            .map(|line| {
                let trimmed = line.trim_start();
                if trimmed.starts_with("./") || trimmed.starts_with(".\\") {
                    let indent = &line[..line.len() - trimmed.len()];
                    format!("{indent}& {trimmed}")
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

fn walk_variables(node: tree_sitter::Node<'_>, source: &[u8], scan: &mut ScopeScan) {
    if node.kind() == "variable" {
        if let Ok(text) = node.utf8_text(source) {
            scan_variable(node, text, source, scan);
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk_variables(child, source, scan);
    }
}

fn scan_variable(node: tree_sitter::Node<'_>, text: &str, source: &[u8], scan: &mut ScopeScan) {
    if assignment_target(node) {
        return;
    }
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("$env:") {
        scan_name(&text[5..], scan);
        return;
    }
    if lower == "$env" && source.get(node.end_byte()) == Some(&b':') {
        scan.hide("uses a malformed PowerShell environment reference, so environment readers cannot be proven absent");
    }
    if lower.starts_with("${env:") && lower.ends_with('}') {
        scan_name(&text[6..text.len() - 1], scan);
    }
}

fn assignment_target(node: tree_sitter::Node<'_>) -> bool {
    let mut current = node;
    while let Some(parent) = current.parent() {
        if parent.kind() == "left_assignment_expression" {
            return true;
        }
        if !parent.kind().ends_with("expression") {
            return false;
        }
        current = parent;
    }
    false
}

fn scan_name(name: &str, scan: &mut ScopeScan) {
    if !name.is_empty() && !name.contains(['$', '`', '*', '?', '[', ']']) {
        scan.reader(name.to_string());
    } else {
        scan.hide("uses a dynamic or malformed PowerShell environment reference, so environment readers cannot be proven absent");
    }
}

fn has_non_comment_child(node: tree_sitter::Node<'_>) -> bool {
    let mut cursor = node.walk();
    let any = node.named_children(&mut cursor).any(|child| {
        child.kind() != "comment" && (child.kind() != "ERROR" || child.named_child_count() > 0)
    });
    any
}
