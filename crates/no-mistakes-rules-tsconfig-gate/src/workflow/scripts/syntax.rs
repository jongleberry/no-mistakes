//! Only direct, foreground commands may summarize the caller's shell.
use crate::command_scan::static_tokens;
use std::ops::Range;
use tree_sitter::{Node, Parser};

pub(super) struct Command {
    pub span: Range<usize>,
    pub effect: Effect,
    pub writes: bool,
    pub sources: Vec<String>,
}

pub(super) enum Effect {
    Print,
    Source(Option<String>),
    Options,
    Exit(bool),
    Return(bool),
    False,
    RunnerFile,
    Unknown,
}

pub(super) fn commands(text: &str, workflow: bool) -> Option<Vec<Command>> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(text, None)?;
    let root = tree.root_node();
    if root.has_error()
        || root
            .children(&mut root.walk())
            .any(|node| node.kind() == "&")
    {
        return Some(vec![command(root, text)]);
    }
    let mut commands = Vec::new();
    let mut cursor = root.walk();
    for node in root.children(&mut cursor) {
        match node.kind() {
            "comment" | ";" => continue,
            "list" if workflow => {
                // Bash lists associate to the left. Walk the spine iteratively
                // so a long chain cannot exhaust the stack.
                let start = commands.len();
                let mut left = node;
                while left.kind() == "list" && left.child(1)?.kind() == "&&" {
                    commands.push(command(left.child(2)?, text));
                    left = left.child(0)?;
                }
                commands.push(command(left, text));
                commands[start..].reverse();
            }
            _ => commands.push(command(node, text)),
        }
    }
    Some(commands)
}

// A proven print before a source cannot change its outcome. Fold just
// those prefixes so the failure scanner sees a leading exit or false.
pub(super) fn source_start(text: &str, nodes: &[Command], index: usize) -> usize {
    let mut start = nodes[index].span.start;
    for previous in nodes[..index].iter().rev() {
        if !matches!(previous.effect, Effect::Print)
            || text[previous.span.end..start].trim() != "&&"
        {
            break;
        }
        start = previous.span.start;
    }
    start
}

fn command(node: Node<'_>, text: &str) -> Command {
    let raw = &text[node.byte_range()];
    let effect = match node.kind() {
        "command" => classify(raw),
        "redirected_statement"
            if node.child_by_field_name("body").is_some_and(|body| {
                matches!(classify(&text[body.byte_range()]), Effect::Print)
            }) && node.child_count() == 2
                && node.child(1).is_some_and(|r| runner_file(r, text)) =>
        {
            Effect::RunnerFile
        }
        _ => Effect::Unknown,
    };
    let mut command = Command {
        span: node.byte_range(),
        effect,
        writes: false,
        sources: Vec::new(),
    };
    // Compound commands cannot prove shell behavior, but their redirects
    // and literal sources can still change the next step's environment.
    if matches!(command.effect, Effect::Unknown) {
        let mut cursor = node.walk();
        loop {
            let child = cursor.node();
            match child.kind() {
                "file_redirect" => command.writes |= runner_file(child, text),
                "command" => {
                    if let Effect::Source(Some(path)) = classify(&text[child.byte_range()]) {
                        command.sources.push(path);
                    }
                }
                _ => {}
            }
            if cursor.goto_first_child() {
                continue;
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return command;
                }
            }
        }
    }
    command
}

fn runner_file(node: Node<'_>, text: &str) -> bool {
    let redirect = &text[node.byte_range()];
    let Some(path) = redirect
        .strip_prefix(">>")
        .or_else(|| redirect.strip_prefix('>'))
    else {
        return false;
    };
    let path = path.trim();
    let path = path
        .strip_prefix('"')
        .and_then(|p| p.strip_suffix('"'))
        .unwrap_or(path);
    matches!(
        path,
        "$GITHUB_ENV" | "$GITHUB_PATH" | "${GITHUB_ENV}" | "${GITHUB_PATH}"
    )
}

fn classify(raw: &str) -> Effect {
    // A process substitution executes even when passed to a harmless builtin.
    if raw.contains(['<', '>']) {
        return Effect::Unknown;
    }
    let Some(tokens) = static_tokens(raw) else {
        return match raw.split_ascii_whitespace().next() {
            Some("source" | ".") => Effect::Source(None),
            _ => Effect::Unknown,
        };
    };
    let (name, args) = tokens.split_first().expect("a command has a name");
    match name.as_str() {
        "source" | "." => Effect::Source(match args {
            [path] if !path.starts_with('-') && !path.contains(['*', '?', '[', '{', '\\']) => {
                Some(path.clone())
            }
            _ => None,
        }),
        "true" | ":" | "echo" => Effect::Print,
        "printf"
            if args.first().is_some_and(|fmt| {
                !fmt.starts_with('-') && !fmt.replace("%s", "").contains('%')
            }) =>
        {
            Effect::Print
        }
        "set"
            if matches!(args, [flag] if matches!(flag.as_str(), "-e" | "+e" | "-eu" | "-u" | "+u"))
                || matches!(args, [flag, option] if matches!(flag.as_str(), "-o" | "+o") && matches!(option.as_str(), "pipefail" | "errexit" | "nounset")) =>
        {
            Effect::Options
        }
        "false" => Effect::False,
        "exit" | "return" => {
            // An omitted status depends on the caller, so only cache explicit statuses.
            let failed = match args {
                [status] => match status.parse::<u8>() {
                    Ok(n) => n != 0,
                    Err(_) => return Effect::Unknown,
                },
                _ => return Effect::Unknown,
            };
            if name == "exit" {
                Effect::Exit(failed)
            } else {
                Effect::Return(failed)
            }
        }
        _ => Effect::Unknown,
    }
}
