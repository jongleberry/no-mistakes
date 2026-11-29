use crate::codebase::rules::github_actions_download_integrity::words;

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

pub(super) fn shell_base(shell: &str) -> &str {
    let token = shell.split_whitespace().next().unwrap_or(shell);
    token.rsplit(['/', '\\']).next().unwrap_or(token)
}

pub(super) fn known_shell(name: &str) -> bool {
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

pub(super) fn pipeline_groups(
    commands: &[words::Command],
    last_pipe_in_parent: bool,
) -> Vec<Option<usize>> {
    let mut starts = Vec::new();
    let mut groups = vec![None; commands.len()];
    for (index, command) in commands.iter().enumerate() {
        let Some(lead) = command.words.first() else {
            continue;
        };
        match lead.text.as_str() {
            "{" => starts.push(index),
            "}" => {
                if let Some(start) = starts.pop() {
                    if command.pipes_to_next || commands[start].pipeline && !last_pipe_in_parent {
                        groups[start] = Some(index);
                    }
                }
            }
            _ => {}
        }
    }
    groups
}
