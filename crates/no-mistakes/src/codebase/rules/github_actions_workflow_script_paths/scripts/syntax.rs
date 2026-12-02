use super::{paths::unanalyzable, ScriptHit, WorkingDir};
use crate::codebase::rules::github_actions_download_integrity::words;

mod bash_scope;
mod options;
pub(super) use bash_scope::BashScope;
pub(super) use options::{enables_monitor, pipeline_setting, uncertain_pipeline};

pub(super) fn control_depth(words: &[words::Word]) -> (usize, usize) {
    let mut opens = 0;
    let mut closes = 0;
    for word in words {
        match word.text.as_str() {
            "if" | "while" | "until" | "for" | "case" => opens += 1,
            "fi" | "done" | "esac" => closes += 1,
            _ => {}
        }
    }
    (opens, closes)
}

// GitHub Actions splits `shell:` templates with .NET's `ProcessStartInfo.Arguments`
// (CommandLineToArgvW double-quote + backslash-before-quote rules; apostrophes and
// non-quote Windows `\` stay literal). POSIX shell parsers (`words::parse`,
// `split_quoted_words`) mangle Windows paths and single quotes, and no workspace
// crate implements .NET/Windows argv splitting.
pub(super) fn shell_tokens(shell: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut in_quotes = false;
    let mut chars = shell.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let mut slashes = 1usize;
            while chars.peek() == Some(&'\\') {
                chars.next();
                slashes += 1;
            }
            if chars.peek() == Some(&'"') {
                current.extend(std::iter::repeat_n('\\', slashes / 2));
                if slashes % 2 == 1 {
                    chars.next();
                    current.push('"');
                }
            } else {
                current.extend(std::iter::repeat_n('\\', slashes));
            }
            started = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
            started = true;
            continue;
        }
        if ch.is_whitespace() && !in_quotes {
            if started {
                words.push(std::mem::take(&mut current));
                started = false;
            }
        } else {
            current.push(ch);
            started = true;
        }
    }
    if started {
        words.push(current);
    }
    words
}

pub(super) fn shell_base(shell: &str) -> String {
    let tokens = shell_tokens(shell);
    let token = tokens.first().map(String::as_str).unwrap_or(shell);
    token.rsplit(['/', '\\']).next().unwrap_or(token).to_string()
}

pub(super) fn shell_invocation_options(shell: &str) -> Vec<String> {
    shell_tokens(shell)
        .into_iter()
        .skip(1)
        .take_while(|arg| arg != "{0}")
        .collect()
}

fn known_shell(name: &str) -> bool {
    matches!(
        name,
        "bash" | "sh" | "zsh" | "dash" | "ash" | "ksh" | "pwsh" | "powershell"
    )
}

pub(super) fn syntax_abstention(parsed: &words::Parse) -> Option<&'static str> {
    if parsed.unterminated_heredoc {
        return Some("an unterminated here-document");
    }
    if parsed.unterminated_quote {
        return Some("an unterminated quote");
    }
    parsed
        .unterminated_substitution
        .then_some("an unterminated shell expansion")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CompoundKind {
    Brace,
    If,
    Loop,
    Case,
}

pub(super) fn pipeline_groups(
    commands: &[words::Command],
    subshells: &[(usize, usize)],
) -> Vec<Vec<(usize, bool)>> {
    let mut starts: Vec<(CompoundKind, usize, bool)> = Vec::new();
    let mut groups = vec![Vec::new(); commands.len()];
    for (index, command) in commands.iter().enumerate() {
        let mut seen_prefix = false;
        for word in &command.words {
            let text = word.text.as_str();
            if matches!(text, "time" | "!") {
                continue;
            }
            if matches!(text, "then" | "do" | "else" | "elif") {
                seen_prefix = true;
                continue;
            }
            let open = match text {
                "{" => Some(CompoundKind::Brace),
                "if" => Some(CompoundKind::If),
                "while" | "until" | "for" => Some(CompoundKind::Loop),
                "case" => Some(CompoundKind::Case),
                _ => None,
            };
            if let Some(kind) = open {
                let receives_pipe = !seen_prefix && index > 0 && commands[index - 1].pipes_to_next;
                starts.push((kind, index, receives_pipe));
                seen_prefix = true;
                continue;
            }
            let close = match text {
                "}" => Some(CompoundKind::Brace),
                "fi" => Some(CompoundKind::If),
                "done" => Some(CompoundKind::Loop),
                "esac" => Some(CompoundKind::Case),
                _ => None,
            };
            if let Some(kind) = close {
                if starts
                    .last()
                    .is_some_and(|&(open_kind, _, _)| open_kind == kind)
                {
                    if let Some((_, start, receives_pipe)) = starts.pop() {
                        if command.pipes_to_next || receives_pipe {
                            let end = if kind == CompoundKind::Brace {
                                index
                            } else {
                                index + 1
                            };
                            groups[start].push((end, !command.pipes_to_next));
                        }
                    }
                }
                seen_prefix = true;
                continue;
            }
            break;
        }
    }
    for ending in &mut groups {
        ending.reverse();
    }
    for &(start, end) in subshells {
        let start = commands
            .partition_point(|command| command.anchor <= start)
            .saturating_sub(1);
        let end = commands.partition_point(|command| command.anchor < end);
        if let Some(group) = groups.get_mut(start) {
            group.push((end, false));
            group.sort_by_key(|&(end, _)| std::cmp::Reverse(end));
        }
    }
    groups
}

pub(super) fn mask_subshell_delimiters<'a>(
    script: &'a str,
    subshells: &[(usize, usize)],
) -> std::borrow::Cow<'a, str> {
    if subshells.is_empty() {
        return script.into();
    }
    let delimiters: crate::fx::FxHashSet<_> = subshells
        .iter()
        .flat_map(|&(start, end)| [start, end - 1])
        .collect();
    script
        .chars()
        .enumerate()
        .map(|(offset, ch)| {
            if delimiters.contains(&offset) && matches!(ch, '(' | ')') {
                ' '
            } else {
                ch
            }
        })
        .collect::<String>()
        .into()
}

pub(in super::super) fn scan_run(
    script: &str,
    shell: Option<&str>,
    initial_dir: WorkingDir,
    script_dirs: &[String],
) -> Vec<ScriptHit> {
    if let Some(name) = shell.map(shell_base).filter(|name| !known_shell(name)) {
        return vec![unanalyzable(
            1,
            name.clone(),
            format!(
                "runs with shell `{name}`, which this check cannot parse, so repository scripts in the step were not checked against workflow path filters. Use a shell this check parses."
            ),
        )];
    }
    super::scan_script_in_shell(script, initial_dir, script_dirs, shell)
}
