use super::{paths::unanalyzable, ScriptHit, WorkingDir};
use crate::codebase::rules::github_actions_download_integrity::words;

mod option_scope;
mod options;
pub(super) use option_scope::OptionScope;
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

pub(super) fn shell_base(shell: &str) -> &str {
    let token = shell.split_whitespace().next().unwrap_or(shell);
    token.rsplit(['/', '\\']).next().unwrap_or(token)
}

pub(super) fn shell_invocation_options(shell: &str) -> impl Iterator<Item = &str> {
    shell
        .split_whitespace()
        .skip(1)
        .take_while(|arg| arg.trim_matches(['\'', '"']) != "{0}")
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

pub(super) fn pipeline_groups(commands: &[words::Command]) -> Vec<Vec<(usize, bool)>> {
    let mut starts = Vec::new();
    let mut groups = vec![Vec::new(); commands.len()];
    for (index, command) in commands.iter().enumerate() {
        let words = command
            .words
            .iter()
            .skip_while(|word| matches!(word.text.as_str(), "time" | "!"));
        for (slot, word) in words.enumerate() {
            match word.text.as_str() {
                "{" => {
                    let receives_pipe = slot == 0 && index > 0 && commands[index - 1].pipes_to_next;
                    starts.push((index, receives_pipe));
                }
                "}" => {
                    if let Some((start, receives_pipe)) = starts.pop() {
                        if command.pipes_to_next || receives_pipe {
                            groups[start].push((index, !command.pipes_to_next));
                        }
                    }
                }
                _ => break,
            }
        }
    }
    for ending in &mut groups {
        ending.reverse();
    }
    groups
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
            name.to_string(),
            format!(
                "runs with shell `{name}`, which this check cannot parse, so repository scripts in the step were not checked against workflow path filters. Use a shell this check parses."
            ),
        )];
    }
    super::scan_script_in_shell(script, initial_dir, script_dirs, shell)
}
