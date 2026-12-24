use crate::download_integrity::words::{command_at, Command, Word};
use crate::run_command_policy::matcher::is_dynamic_word;
use crate::run_command_policy::options::CompiledOptions;

/// The first of `commands` after which the shell's environment may differ.
/// Only `requireEnv` reads it, so nothing is looked at without one.
pub(in super::super) fn first_change(
    commands: &[Command],
    compiled: &CompiledOptions,
) -> Option<usize> {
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
