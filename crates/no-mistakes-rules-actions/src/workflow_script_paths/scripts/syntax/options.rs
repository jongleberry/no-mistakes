use super::super::{
    paths::{is_dynamic_word, unanalyzable},
    pipeline::{PipelineUncertainty, UncertainOption},
    ScriptHit,
};
use crate::download_integrity::words;

const SET_OPTION_NAMES: &str = "allexport braceexpand emacs errexit errtrace functrace hashall +    histexpand history ignoreeof interactive-comments keyword monitor noclobber noexec noglob +    nolog notify nounset onecmd physical pipefail posix privileged verbose vi xtrace";

fn last_pipe_setting(
    words: &[words::Word],
    dynamic: bool,
) -> Result<Option<bool>, (UncertainOption, &'static str)> {
    let mut set = false;
    let mut unset = false;
    let mut shell_options = false;
    let mut names = words;
    while let Some((flag, rest)) = names.split_first() {
        if is_dynamic_word(flag, dynamic) {
            if set || unset || !rest.is_empty() || flag.expansion_may_split {
                return Err((
                    UncertainOption::Both,
                    "changes an unresolved Bash shell option",
                ));
            }
            return Ok(None);
        }
        if flag.text == "--" {
            names = rest;
            break;
        }
        if flag.text == "-" || !flag.text.starts_with('-') {
            break;
        }
        names = rest;
        for option in flag.text.trim_start_matches('-').chars() {
            match option {
                's' => set = true,
                'u' => unset = true,
                'o' => shell_options = true,
                'p' | 'q' => {}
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
        return Err((
            UncertainOption::Both,
            "changes an unresolved Bash shell option",
        ));
    }
    if shell_options {
        return if names.iter().any(|word| word.text == "monitor") {
            Err((UncertainOption::Monitor, "changes Bash job control"))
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
    monitor_may_be_enabled(options.map(|text| (text, false, false)), false)
}

fn monitor_may_be_enabled<'a>(
    options: impl Iterator<Item = (&'a str, bool, bool)>,
    set_builtin: bool,
) -> bool {
    let mut options = options.peekable();
    let mut enabled = false;
    while let Some((option, dynamic, may_split)) = options.next() {
        if dynamic || may_split {
            return true;
        }
        if matches!(option, "--" | "-") || !option.starts_with(['-', '+']) {
            break;
        }
        if set_builtin && (option.starts_with("--") || option.starts_with("++")) {
            return false;
        }
        if matches!(option, "--rcfile" | "--init-file") {
            let _ = options.next();
            continue;
        }
        let is_minus = option.starts_with('-');
        let Some(flags) = option
            .strip_prefix(if is_minus { '-' } else { '+' })
            .filter(|flags| !flags.starts_with(if is_minus { '-' } else { '+' }))
        else {
            continue;
        };
        for flag in flags.chars() {
            // Bash validates short flag spellings before applying any of them.
            if set_builtin && !"abefhkmnoprtuvxBCEHPT".contains(flag) {
                return false;
            }
            match flag {
                'm' => enabled = is_minus,
                'o' => {
                    if let Some(&(name, dynamic, may_split)) = options.peek() {
                        if may_split || (is_minus && dynamic) {
                            return true;
                        }
                        if dynamic {
                            options.next();
                        } else if !name.starts_with(['-', '+']) {
                            options.next();
                            if name == "monitor" {
                                enabled = is_minus;
                            } else if set_builtin
                                && !SET_OPTION_NAMES
                                    .split_ascii_whitespace()
                                    .any(|option| option == name)
                            {
                                return enabled;
                            }
                        }
                    }
                }
                'O' if options
                    .next()
                    .is_some_and(|(_, dynamic, may_split)| dynamic || may_split) =>
                {
                    return true;
                }
                _ => {}
            }
        }
    }
    enabled
}

pub(in super::super) fn pipeline_setting(
    name: &str,
    command: &words::Command,
    at: usize,
    line: usize,
    conditional: bool,
) -> Result<Option<bool>, PipelineUncertainty> {
    let args = &command.words[at + 1..];
    if name == "set"
        && monitor_may_be_enabled(
            args.iter().map(|word| {
                (
                    word.text.as_str(),
                    is_dynamic_word(word, command.dynamic),
                    word.expansion_may_split,
                )
            }),
            true,
        )
    {
        return Err(PipelineUncertainty {
            option: UncertainOption::Monitor,
            hit: uncertain_pipeline(line, "may enable Bash job control"),
        });
    }
    if name != "shopt" {
        return Ok(None);
    }
    match last_pipe_setting(args, command.dynamic) {
        Ok(Some(_)) if conditional => Err(PipelineUncertainty {
            option: UncertainOption::Lastpipe,
            hit: uncertain_pipeline(
                line,
                "changes Bash lastpipe in a conditional or compound command",
            ),
        }),
        Ok(setting) => Ok(setting),
        Err((option, reason)) => Err(PipelineUncertainty {
            option,
            hit: uncertain_pipeline(line, reason),
        }),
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
