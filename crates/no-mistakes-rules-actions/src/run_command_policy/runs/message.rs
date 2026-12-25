use crate::run_command_policy::judge::{Hit, HitKind};
use crate::run_command_policy::RULE_ID;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;

fn prefix(rel: &str, line: usize, place: Option<&str>) -> String {
    match place {
        Some(place) => format!("{rel}:{line}: {place}"),
        None => format!("{rel}:{line}:"),
    }
}

pub(super) fn build_finding(
    rel: &str,
    line: usize,
    place: Option<&str>,
    hit: &Hit,
    rule_message: Option<&str>,
) -> RuleFinding {
    let head = prefix(rel, line, place);
    let (target, message) = match &hit.kind {
        HitKind::MissingRequired {
            command,
            required,
            policy_message,
        } => {
            let tail = custom_or_default(policy_message.as_deref(), || {
                format!("Add `{required}` to the `{command}` command.")
            });
            (
                command.clone(),
                format!("{head} runs `{command}` without required argument `{required}`. {tail}"),
            )
        }
        HitKind::MissingAnyRequired {
            command,
            alternatives,
            policy_message,
        } => {
            let alts = alternatives
                .iter()
                .map(|item| format!("`{item}`"))
                .collect::<Vec<_>>()
                .join(" or ");
            let tail = custom_or_default(policy_message.as_deref(), || {
                format!("Pass one of those arguments to `{command}`.")
            });
            (
                command.clone(),
                format!("{head} runs `{command}` without any of {alts}. {tail}"),
            )
        }
        HitKind::MissingEnv {
            command,
            name,
            policy_message,
        } => {
            let tail = custom_or_default(policy_message.as_deref(), || {
                format!("Set `{name}` in the step, job, or workflow `env`, or as a leading `{name}=value` assignment.")
            });
            (
                command.clone(),
                format!("{head} runs `{command}` without required env `{name}`. {tail}"),
            )
        }
        HitKind::ForbiddenArg {
            command,
            argument,
            pattern,
            policy_message,
        } => {
            let tail = custom_or_default(policy_message.as_deref(), || {
                format!("Rewrite the `{command}` invocation without that argument pattern.")
            });
            (
                command.clone(),
                format!(
                    "{head} passes forbidden argument `{argument}` to `{command}` (matched `/{pattern}/`). {tail}"
                ),
            )
        }
        HitKind::Unwrapped {
            command,
            wrapper,
            reason,
            except,
        } => {
            let because = reason
                .as_deref()
                .map_or_else(String::new, |reason| format!(": {reason}"));
            let list = match except {
                Some(name) if name == command => {
                    ", or list it in `requireWrapper.except`".to_string()
                }
                Some(name) => format!(", or list `{name}` in `requireWrapper.except`"),
                None => String::new(),
            };
            let tail = format!("Run it under `{wrapper}`{list}.");
            (
                command.clone(),
                format!("{head} runs `{command}` outside `{wrapper}`{because}. {tail}"),
            )
        }
        HitKind::OverLimit {
            wrapper,
            max,
            certain: false,
        } => (
            "unanalyzable".to_string(),
            format!("{head} may start more than {max} `{wrapper}` one after another. The number depends on a loop, a condition or a job that cannot be counted from the file. Put one `{wrapper}` around all of it."),
        ),
        HitKind::OverLimit { wrapper, max, .. } => {
            let plural = if *max == 1 { "" } else { "s" };
            let tail = custom_or_default(rule_message, || {
                format!("Start one script or one `bash -c` under `{wrapper}`, or split the step.")
            });
            (
                wrapper.clone(),
                format!("{head} can start more than {max} command{plural} under `{wrapper}` one after another, and their limits add up. {tail}"),
            )
        }
        HitKind::Unanalyzable { detail, .. } => {
            ("unanalyzable".to_string(), format!("{head} {detail}"))
        }
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line,
        message: with_message(
            rule_message.filter(|_| !hit.kind.has_policy_message()),
            message,
        ),
        import: None,
        target: Some(target),
    }
}

fn custom_or_default(custom: Option<&str>, fallback: impl FnOnce() -> String) -> String {
    match custom {
        Some(text) => text.to_string(),
        None => fallback(),
    }
}
