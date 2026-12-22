//! Shell word decoding, wrapper stripping, and invocation parsing for `gh_api_shell`.

use super::shell::{step_dir, DirState};
use crate::cache_key_policy::shell_bash::{push_ansi_c, push_double_quoted};
use tree_sitter::Node;

pub(super) enum ShellInvocation {
    Script(String),
    Inline { source: String, row: usize },
}

pub(super) fn decode_static(script: &str, node: Node<'_>) -> Option<String> {
    let mut out = String::new();
    match node.kind() {
        "word" | "number" => push_unquoted_unescape(&script[node.byte_range()], &mut out),
        "raw_string" => {
            out.push_str(
                script[node.byte_range()]
                    .strip_prefix('\'')?
                    .strip_suffix('\'')?,
            );
        }
        "ansi_c_string" => push_ansi_c(&script[node.byte_range()], &mut out),
        "string" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() != "string_content" {
                    return None;
                }
                push_double_quoted(&script[child.byte_range()], &mut out);
            }
        }
        "command_name" | "concatenation" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                out.push_str(&decode_static(script, child)?);
            }
        }
        _ => return None,
    }
    (!out.contains("${{")).then_some(out)
}

fn push_unquoted_unescape(raw: &str, out: &mut String) {
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next().filter(|&c| c != '\n') {
                out.push(next);
            }
        } else {
            out.push(ch);
        }
    }
}

pub(super) fn skip_command_wrappers<'a>(
    script: &str,
    mut words: &'a [Node<'a>],
    mut dir: DirState,
) -> (&'a [Node<'a>], DirState) {
    loop {
        let Some(&head) = words.first() else {
            return (words, dir);
        };
        let Some(name) = decode_static(script, head) else {
            return (words, dir);
        };
        let (value_flags, allow_assign, chdir) = match name.as_str() {
            "env" => (&["-u", "--unset", "-S", "--split-string"][..], true, true),
            "sudo" => (
                &[
                    "-u", "--user", "-g", "--group", "-C", "-h", "--host", "-p", "--prompt",
                ][..],
                false,
                false,
            ),
            "command" | "time" | "noglob" | "nohup" | "exec" => (&[][..], false, false),
            _ => return (words, dir),
        };
        words = &words[1..];
        let mut after_dash = false;
        while let Some(&node) = words.first() {
            let Some(word) = decode_static(script, node) else {
                return (words, dir);
            };
            if !after_dash && word == "--" {
                after_dash = true;
                words = &words[1..];
            } else if !after_dash && chdir && matches!(word.as_str(), "-C" | "--chdir") {
                if let Some(&t) = words.get(1) {
                    step_dir(&mut dir, &decode_static(script, t).unwrap_or_default());
                }
                words = &words[words.len().min(2)..];
            } else if !after_dash && value_flags.contains(&word.as_str()) {
                words = &words[words.len().min(2)..];
            } else if (!after_dash && word.starts_with('-'))
                || (allow_assign && word.contains('=') && !word.starts_with('='))
            {
                words = &words[1..];
            } else {
                break;
            }
        }
    }
}

pub(super) fn parse_cd_target(script: &str, args: &[Node<'_>]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        let word = decode_static(script, args[i])?;
        if word == "--" {
            return Some(
                args.get(i + 1)
                    .and_then(|n| decode_static(script, *n))
                    .unwrap_or_default(),
            );
        }
        if word == "-" {
            return Some("-".to_owned());
        }
        if word.starts_with('-')
            && word[1..]
                .bytes()
                .all(|b| matches!(b, b'L' | b'P' | b'e' | b'@'))
        {
            i += 1;
            continue;
        }
        return Some(word);
    }
    Some(String::new())
}

pub(super) fn parse_shell_invocation(
    script: &str,
    name: &str,
    args: &[Node<'_>],
) -> Option<ShellInvocation> {
    let base = name.rsplit('/').next().unwrap_or(name);
    if matches!(base, "bash" | "sh" | "zsh" | "dash" | "ash" | "ksh") {
        let (mut i, mut inline_cmd, mut stop) = (0, false, false);
        while i < args.len() {
            let word = decode_static(script, args[i])?;
            if !stop && matches!(word.as_str(), "--" | "-") {
                stop = true;
                i += 1;
            } else if !stop && matches!(word.as_str(), "--rcfile" | "--init-file") {
                i += 2;
            } else if !stop && word.starts_with("--") {
                i += 1;
            } else if !stop && word.len() > 1 && (word.starts_with('-') || word.starts_with('+')) {
                inline_cmd |= word.starts_with('-') && word[1..].contains('c');
                i += if word.ends_with('o') || word.ends_with('O') {
                    2
                } else {
                    1
                };
            } else if inline_cmd {
                return Some(ShellInvocation::Inline {
                    source: word,
                    row: args[i].start_position().row,
                });
            } else {
                return (!word.contains('$')).then_some(ShellInvocation::Script(word));
            }
        }
        return None;
    }
    if base == "source" || name == "." {
        let idx = usize::from(
            args.first()
                .and_then(|n| decode_static(script, *n))
                .as_deref()
                == Some("--"),
        );
        let path = decode_static(script, *args.get(idx)?)?;
        return (!path.contains('$')).then_some(ShellInvocation::Script(path));
    }
    (name.starts_with("./") || name.ends_with(".sh"))
        .then(|| ShellInvocation::Script(name.to_owned()))
        .filter(|_| !name.contains('$'))
}
