use super::super::super::unquote;
use super::{apply_suffix, eval_dir_expr, ResolvedDir, ScriptOrigin};
use crate::workflow_script_paths::scripts::resolve_rel_path;
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(in super::super) fn cd_target_arg<'a>(command: Node<'a>, script: &str) -> Option<Node<'a>> {
    if command.kind() != "command" {
        return None;
    }
    let name = command.child_by_field_name("name")?;
    if unquote(&script[name.byte_range()]) != "cd" {
        return None;
    }
    let mut cursor = command.walk();
    for child in command.named_children(&mut cursor) {
        if child.kind() == "variable_assignment"
            || (child.kind() == "file_redirect" && !is_output_redirect(child, script))
        {
            return None;
        }
    }
    let mut arg_cursor = command.walk();
    let mut args = command.children_by_field_name("argument", &mut arg_cursor);
    let mut stop_opts = false;
    let mut target = None;
    for arg in args.by_ref() {
        let word = unquote(&script[arg.byte_range()]);
        if !stop_opts && word == "--" {
            stop_opts = true;
            continue;
        }
        if !stop_opts
            && word.len() > 1
            && word.starts_with('-')
            && word[1..]
                .bytes()
                .all(|b| matches!(b, b'L' | b'P' | b'e' | b'@'))
        {
            continue;
        }
        if target.is_some() {
            return None;
        }
        target = Some(arg);
    }
    target
}

pub(super) fn eval_cmd_subst(
    node: Node<'_>,
    script: &str,
    values: &BTreeMap<&str, ResolvedDir>,
    origin: Option<ScriptOrigin<'_>>,
) -> Option<ResolvedDir> {
    let raw = &script[node.byte_range()];
    if !raw.starts_with("$(") || !raw.ends_with(')') {
        return None;
    }
    let mut cursor = node.walk();
    let mut body = node
        .named_children(&mut cursor)
        .filter(|child| child.kind() != "comment");
    let only = body.next()?;
    if body.next().is_some() {
        return None;
    }
    match only.kind() {
        "command" => eval_dirname(only, script, values, origin),
        "list" => eval_cd_pwd(only, script, values, origin),
        _ => None,
    }
}

fn eval_dirname(
    command: Node<'_>,
    script: &str,
    values: &BTreeMap<&str, ResolvedDir>,
    origin: Option<ScriptOrigin<'_>>,
) -> Option<ResolvedDir> {
    let name = command.child_by_field_name("name")?;
    if unquote(&script[name.byte_range()]) != "dirname" {
        return None;
    }
    let mut cursor = command.walk();
    if command
        .named_children(&mut cursor)
        .any(|c| matches!(c.kind(), "variable_assignment" | "file_redirect"))
    {
        return None;
    }
    let mut arg_cursor = command.walk();
    let mut args = command.children_by_field_name("argument", &mut arg_cursor);
    let mut arg = args.next()?;
    if unquote(&script[arg.byte_range()]) == "--" {
        arg = args.next()?;
    }
    if args.next().is_some() {
        return None;
    }
    if is_script_path_atom(arg, script, origin) {
        let path = origin?.path;
        return resolve_rel_path(path, "..").map(ResolvedDir::RepoRoot);
    }
    let inner = eval_dir_expr(arg, script, values, origin)?;
    apply_suffix(inner, "..")
}

fn eval_cd_pwd(
    list: Node<'_>,
    script: &str,
    values: &BTreeMap<&str, ResolvedDir>,
    origin: Option<ScriptOrigin<'_>>,
) -> Option<ResolvedDir> {
    if list.child(1)?.kind() != "&&" {
        return None;
    }
    let cd_node = unwrap_output_redirect(list.child(0)?, script)?;
    let target = cd_target_arg(cd_node, script)?;
    let pwd_node = list.child(2)?;
    if !is_plain_pwd(pwd_node, script) {
        return None;
    }
    eval_dir_expr(target, script, values, origin)
}

fn is_plain_pwd(node: Node<'_>, script: &str) -> bool {
    if node.kind() != "command" {
        return false;
    }
    let Some(name) = node.child_by_field_name("name") else {
        return false;
    };
    if unquote(&script[name.byte_range()]) != "pwd" {
        return false;
    }
    let mut cursor = node.walk();
    if node
        .named_children(&mut cursor)
        .any(|c| matches!(c.kind(), "variable_assignment" | "file_redirect"))
    {
        return false;
    }
    let mut arg_cursor = node.walk();
    let valid = node
        .children_by_field_name("argument", &mut arg_cursor)
        .all(|arg| matches!(unquote(&script[arg.byte_range()]), "-L" | "-P"));
    valid
}

fn unwrap_output_redirect<'a>(node: Node<'a>, script: &str) -> Option<Node<'a>> {
    if node.kind() != "redirected_statement" {
        return Some(node);
    }
    let body = node.child_by_field_name("body")?;
    let mut cursor = node.walk();
    let all_output = node
        .named_children(&mut cursor)
        .filter(|c| c.id() != body.id())
        .all(|c| c.kind() == "file_redirect" && is_output_redirect(c, script));
    all_output.then_some(body)
}

fn is_output_redirect(node: Node<'_>, script: &str) -> bool {
    let raw = script[node.byte_range()].trim_start();
    let rest = raw.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.starts_with('>') || rest.starts_with("&>")
}

fn is_script_path_atom(node: Node<'_>, script: &str, origin: Option<ScriptOrigin<'_>>) -> bool {
    let Some(origin) = origin else {
        return false;
    };
    let atom = if node.kind() == "string" {
        let mut cursor = node.walk();
        let children: Vec<_> = node.named_children(&mut cursor).collect();
        match children.as_slice() {
            [only]
                if only.start_byte() == node.start_byte() + 1
                    && only.end_byte() == node.end_byte() - 1 =>
            {
                *only
            }
            _ => return false,
        }
    } else {
        node
    };
    let text = &script[atom.byte_range()];
    match atom.kind() {
        "expansion" => {
            matches!(text, "${BASH_SOURCE[0]}" | "${BASH_SOURCE}")
                || (origin.allow_dollar_zero && text == "${0}")
        }
        "simple_expansion" => text == "$BASH_SOURCE" || (origin.allow_dollar_zero && text == "$0"),
        _ => false,
    }
}
