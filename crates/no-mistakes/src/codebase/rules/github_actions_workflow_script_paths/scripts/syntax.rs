use super::{paths::unanalyzable, ScriptHit, WorkingDir};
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

fn last_pipe_setting(words: &[words::Word], dynamic: bool) -> Result<Option<bool>, ()> {
    let (flags, names) = words.split_at(
        words
            .iter()
            .take_while(|word| word.text.starts_with('-'))
            .count(),
    );
    let mut set = false;
    let mut unset = false;
    for flag in flags {
        for option in flag.text.trim_start_matches('-').chars() {
            match option {
                's' => set = true,
                'u' => unset = true,
                'q' => {}
                _ => return Ok(None),
            }
        }
    }
    let enabled = match (set, unset) {
        (true, false) => true,
        (false, true) => false,
        _ => return Ok(None),
    };
    if names
        .iter()
        .any(|word| super::paths::is_dynamic_word(word, dynamic))
    {
        return Err(());
    }
    Ok(names
        .iter()
        .any(|word| word.text == "lastpipe")
        .then_some(enabled))
}

pub(super) fn enables_monitor<'a>(mut options: impl Iterator<Item = &'a str>) -> bool {
    while let Some(option) = options.next() {
        if matches!(option, "--" | "-") || !option.starts_with(['-', '+']) {
            return false;
        }
        if option
            .strip_prefix('-')
            .is_some_and(|flags| !flags.starts_with('-') && flags.contains('m'))
        {
            return true;
        }
        if super::super::shell_cmd::takes_option_name(option)
            && options.next() == Some("monitor")
            && option.starts_with('-')
            && option.ends_with('o')
        {
            return true;
        }
    }
    false
}

pub(super) fn pipeline_setting(
    name: &str,
    command: &words::Command,
    at: usize,
    line: usize,
    conditional: bool,
) -> Result<Option<bool>, ScriptHit> {
    let args = &command.words[at + 1..];
    if name == "set" && enables_monitor(args.iter().map(|word| word.text.as_str())) {
        return Err(uncertain_pipeline(line, "enables Bash job control"));
    }
    if name != "shopt" {
        return Ok(None);
    }
    match last_pipe_setting(args, command.dynamic) {
        Ok(Some(_)) if conditional => {
            Err(uncertain_pipeline(line, "sets Bash lastpipe conditionally"))
        }
        Ok(setting) => Ok(setting),
        Err(()) => Err(uncertain_pipeline(
            line,
            "changes an unresolved Bash shell option",
        )),
    }
}

pub(super) fn uncertain_pipeline(line: usize, reason: &str) -> ScriptHit {
    unanalyzable(
        line,
        "lastpipe".to_string(),
        format!(
            "{reason}, so later pipeline directory changes cannot be checked against workflow path filters. Use literal, unconditional Bash options or invoke scripts by their repository-relative paths."
        ),
    )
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
