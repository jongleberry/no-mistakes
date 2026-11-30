use super::super::super::shell_cmd;
use super::super::{
    paths::{is_dynamic_word, unanalyzable},
    ScriptHit,
};
use crate::codebase::rules::github_actions_download_integrity::words;

fn last_pipe_setting(words: &[words::Word], dynamic: bool) -> Result<Option<bool>, &'static str> {
    let (flags, names) = words.split_at(
        words
            .iter()
            .take_while(|word| word.text.starts_with('-'))
            .count(),
    );
    let mut set = false;
    let mut unset = false;
    let mut shell_options = false;
    for flag in flags {
        for option in flag.text.trim_start_matches('-').chars() {
            match option {
                's' => set = true,
                'u' => unset = true,
                'o' => shell_options = true,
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
    if names.iter().any(|word| is_dynamic_word(word, dynamic)) {
        return Err("changes an unresolved Bash shell option");
    }
    if shell_options {
        return if names.iter().any(|word| word.text == "monitor") {
            Err("changes Bash job control")
        } else {
            Ok(None)
        };
    }
    Ok(names
        .iter()
        .any(|word| word.text == "lastpipe")
        .then_some(enabled))
}

pub(in super::super) fn enables_monitor<'a>(options: impl Iterator<Item = &'a str>) -> bool {
    monitor_may_be_enabled(options.map(|text| (text, false)))
}

fn monitor_may_be_enabled<'a>(mut options: impl Iterator<Item = (&'a str, bool)>) -> bool {
    while let Some((option, _)) = options.next() {
        if matches!(option, "--" | "-") || !option.starts_with(['-', '+']) {
            return false;
        }
        if option
            .strip_prefix('-')
            .is_some_and(|flags| !flags.starts_with('-') && flags.contains('m'))
        {
            return true;
        }
        if shell_cmd::takes_option_name(option)
            && options
                .next()
                .is_some_and(|(name, dynamic)| dynamic || name == "monitor")
            && option.starts_with('-')
            && option.ends_with('o')
        {
            return true;
        }
    }
    false
}

pub(in super::super) fn pipeline_setting(
    name: &str,
    command: &words::Command,
    at: usize,
    line: usize,
    conditional: bool,
) -> Result<Option<bool>, ScriptHit> {
    let args = &command.words[at + 1..];
    if name == "set"
        && monitor_may_be_enabled(
            args.iter()
                .map(|word| (word.text.as_str(), is_dynamic_word(word, command.dynamic))),
        )
    {
        return Err(uncertain_pipeline(line, "may enable Bash job control"));
    }
    if name != "shopt" {
        return Ok(None);
    }
    match last_pipe_setting(args, command.dynamic) {
        Ok(Some(_)) if conditional => {
            Err(uncertain_pipeline(line, "sets Bash lastpipe conditionally"))
        }
        Ok(setting) => Ok(setting),
        Err(reason) => Err(uncertain_pipeline(line, reason)),
    }
}

pub(in super::super) fn uncertain_pipeline(line: usize, reason: &str) -> ScriptHit {
    unanalyzable(
        line,
        "lastpipe".to_string(),
        format!(
            "{reason}, so later pipeline directory changes cannot be checked against workflow path filters. Use literal, unconditional Bash options or invoke scripts by their repository-relative paths."
        ),
    )
}
