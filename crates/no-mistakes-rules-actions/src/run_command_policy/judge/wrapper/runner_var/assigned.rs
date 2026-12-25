//! Detection of runner-variable assignments and unsets inside a Bash tree.

use super::RUNNER_VARS;
use crate::download_integrity::words::basename;
use std::collections::BTreeSet;
use tree_sitter::Node;

/// Collects runner variables assigned or unset anywhere in `root`.
pub(in super::super) fn assigned_in_tree(root: Node<'_>, source: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "variable_assignment" => {
                if let Some(name) = node.child_by_field_name("name") {
                    record(&source[name.byte_range()], &mut out);
                }
            }
            "for_statement" => {
                if let Some(name) = node.child_by_field_name("variable") {
                    record(&source[name.byte_range()], &mut out);
                }
            }
            "unset_command" => record_unset(node, source, &mut out),
            "expansion" => record_expansion_assign(&source[node.byte_range()], &mut out),
            "command" => record_command_assign(node, source, &mut out),
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    out
}

fn record(name: &str, out: &mut BTreeSet<String>) {
    if RUNNER_VARS.iter().any(|(_, var)| *var == name) {
        out.insert(name.to_string());
    }
}

fn record_unset(node: Node<'_>, source: &str, out: &mut BTreeSet<String>) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        let text = &source[child.byte_range()];
        if !text.starts_with('-') {
            record(text, out);
        }
    }
}

fn record_expansion_assign(text: &str, out: &mut BTreeSet<String>) {
    let Some(body) = text.strip_prefix("${") else {
        return;
    };
    for (_, var) in RUNNER_VARS {
        if let Some(rest) = body.strip_prefix(var) {
            if rest.starts_with(":=") || (rest.starts_with('=') && !rest.starts_with("==")) {
                record(var, out);
            }
        }
    }
}

fn record_command_assign(node: Node<'_>, source: &str, out: &mut BTreeSet<String>) {
    let Some(name_node) = node.child_by_field_name("name") else {
        return;
    };
    let name = basename(&source[name_node.byte_range()]);
    let mut cursor = node.walk();
    let args: Vec<&str> = node
        .children_by_field_name("argument", &mut cursor)
        .map(|arg| &source[arg.byte_range()])
        .collect();
    match name.as_str() {
        "read" => record_positional_vars(&args, &['p', 'd', 'i', 'n', 'N', 't', 'u'], out),
        "mapfile" | "readarray" => {
            record_positional_vars(&args, &['d', 'n', 'O', 's', 'u', 'C', 'c'], out);
        }
        "printf" => {
            let mut iter = args.iter();
            while let Some(&arg) = iter.next() {
                if arg == "--" {
                    break;
                }
                if arg == "-v" {
                    if let Some(&target) = iter.next() {
                        record(target, out);
                    }
                } else if let Some(target) = arg.strip_prefix("-v") {
                    record(target, out);
                } else if !arg.starts_with('-') {
                    break;
                }
            }
        }
        _ => {}
    }
}

fn record_positional_vars(args: &[&str], value_flags: &[char], out: &mut BTreeSet<String>) {
    let mut skip = false;
    let mut options = true;
    for &arg in args {
        if skip {
            skip = false;
            continue;
        }
        if options && arg == "--" {
            options = false;
            continue;
        }
        if options && arg.starts_with('-') && !arg.starts_with("--") {
            if let Some(last) = arg.chars().last() {
                skip = value_flags.contains(&last);
            }
            continue;
        }
        record(arg, out);
    }
}
