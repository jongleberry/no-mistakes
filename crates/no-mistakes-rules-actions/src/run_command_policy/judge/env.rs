use super::{unanalyzable, Hit, HitKind};
use crate::download_integrity::words::{command_at, is_assignment, Command, Word};
use crate::run_command_policy::matcher::is_dynamic_word;
use crate::run_command_policy::options::{CompiledOptions, CompiledPolicy};
use std::collections::BTreeSet;

mod wrapper;

#[derive(Clone, Default)]
pub(in crate::run_command_policy) struct EnvState {
    names: BTreeSet<String>,
    unknown: bool,
    mutated: bool,
}

impl EnvState {
    pub(in crate::run_command_policy) fn new(names: BTreeSet<String>, unknown: bool) -> Self {
        Self {
            names,
            unknown,
            mutated: false,
        }
    }

    pub(in crate::run_command_policy) fn unknown_caller() -> Self {
        Self {
            names: BTreeSet::new(),
            unknown: true,
            mutated: false,
        }
    }

    pub(super) fn mark_mutated(&mut self) {
        self.mutated = true;
    }

    pub(super) fn with_assignments(&self, words: &[Word], at: usize) -> Self {
        let mut child = self.clone();
        if wrapper::environment_uncertain(words, at) {
            child.names.clear();
            child.unknown = true;
        } else {
            child.names.extend(assignment_names(words, at));
        }
        child
    }
}

fn assignment_names(words: &[Word], at: usize) -> impl Iterator<Item = String> + '_ {
    words[..at].iter().filter_map(|word| {
        is_assignment(&word.text)
            .then(|| word.text.split_once('=').map(|(name, _)| name.to_string()))
            .flatten()
    })
}

pub(super) fn evaluate_env(
    words: &[Word],
    at: usize,
    policy: &CompiledPolicy,
    state: &EnvState,
    line_offset: usize,
    hits: &mut Vec<Hit>,
) {
    if policy.require_env.is_empty() {
        return;
    }
    if wrapper::environment_uncertain(words, at) {
        let exposed: Vec<_> = policy.require_env.iter().collect();
        let line = words[at].line + line_offset;
        push_unknown(
            hits,
            line,
            policy,
            &exposed,
            "a wrapper may reset the inherited environment before the command runs",
        );
        return;
    }
    let assigned: BTreeSet<_> = assignment_names(words, at).collect();
    let exposed: Vec<_> = policy
        .require_env
        .iter()
        .filter(|name| !assigned.contains(*name))
        .collect();
    if exposed.is_empty() {
        return;
    }
    let missing: Vec<_> = exposed
        .iter()
        .filter(|name| !state.names.contains(**name))
        .copied()
        .collect();
    let line = words[at].line + line_offset;
    if state.mutated {
        push_unknown(
            hits,
            line,
            policy,
            &exposed,
            "shell commands before the invocation may export or unset them",
        );
        return;
    }
    if missing.is_empty() {
        return;
    }
    if state.unknown {
        push_unknown(
            hits,
            line,
            policy,
            &missing,
            "an unknown caller, an earlier step, or the inherited environment may supply them",
        );
        return;
    }
    for name in missing {
        hits.push(Hit {
            line,
            kind: HitKind::MissingEnv {
                command: policy.label.clone(),
                name: name.clone(),
                policy_message: policy.message.clone(),
            },
        });
    }
}

fn push_unknown(
    hits: &mut Vec<Hit>,
    line: usize,
    policy: &CompiledPolicy,
    missing: &[&String],
    reason: &str,
) {
    let names = missing
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    hits.push(unanalyzable(
        line,
        policy.command[0].clone(),
        format!(
            "runs `{}` where required env {names} cannot be proven because {reason}. Set the variable explicitly on the step or command.",
            policy.label
        ),
    ));
}

/// The first of `commands` after which the shell's environment may differ.
/// Only `requireEnv` reads it, so nothing is looked at without one.
pub(super) fn first_change(commands: &[Command], compiled: &CompiledOptions) -> Option<usize> {
    let policies = &compiled.commands;
    if policies.iter().all(|policy| policy.require_env.is_empty()) {
        return None;
    }
    commands.iter().position(|command| {
        command_at(&command.words).is_some_and(|(name, at)| {
            // A name that cannot be read is not judged.
            !is_dynamic_word(&command.words[at], command.dynamic)
                && shell_env_may_change(&name, &command.words, at, compiled)
        })
    })
}

fn shell_env_may_change(name: &str, words: &[Word], at: usize, compiled: &CompiledOptions) -> bool {
    let args: Vec<&str> = words
        .iter()
        .skip(at + 1)
        .map(|word| word.text.as_str())
        .collect();
    let touches_required = |args: &[&str]| {
        args.iter().any(|arg| {
            arg.contains('$')
                || arg.contains('`')
                || compiled.commands.iter().any(|policy| {
                    policy
                        .require_env
                        .iter()
                        .any(|name| arg.split_once('=').map_or(*arg, |(head, _)| head) == name)
                })
        })
    };
    let has_short_flag = |flag: char| {
        args.iter()
            .any(|arg| arg.starts_with('-') && !arg.starts_with("--") && arg[1..].contains(flag))
    };
    match name {
        "source" | "." => true,
        "export" | "unset" => touches_required(&args),
        "declare" | "local" | "readonly" | "typeset" => {
            has_short_flag('x') && touches_required(&args)
        }
        "set" => args.iter().any(|arg| {
            matches!(*arg, "-a" | "+a")
                || *arg == "allexport"
                || (arg.starts_with('-') && !arg.starts_with("--") && arg[1..].contains('a'))
        }),
        _ => false,
    }
}
