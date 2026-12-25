use super::{unanalyzable, Hit, HitKind};
use crate::download_integrity::words::{is_assignment, Word};
use crate::run_command_policy::options::CompiledPolicy;
use std::collections::BTreeSet;

mod change;
mod wrapper;
pub(super) use change::first_change;

#[derive(Clone, Default)]
pub(in crate::run_command_policy) struct EnvState {
    names: BTreeSet<String>,
    tainted_runner_vars: BTreeSet<String>,
    unknown: bool,
    env_mapping_unknown: bool,
    mutated: bool,
    /// The step's shell is not a Bourne one, so `\` escapes no quote.
    literal_backslash: bool,
}

impl EnvState {
    pub(in crate::run_command_policy) fn new(names: BTreeSet<String>, unknown: bool) -> Self {
        Self {
            names,
            unknown,
            ..Self::default()
        }
    }

    pub(in crate::run_command_policy) fn unknown_caller() -> Self {
        Self {
            unknown: true,
            ..Self::default()
        }
    }

    /// The same environment for a script that `literal`ly keeps backslashes.
    pub(in crate::run_command_policy) fn reading(mut self, literal: bool) -> Self {
        self.literal_backslash = literal;
        self
    }

    /// Whether a YAML `env:` mapping or wrapper made runner variables uncertain.
    pub(in crate::run_command_policy) fn with_mapping_unknown(mut self, unknown: bool) -> Self {
        self.env_mapping_unknown = unknown;
        self
    }

    pub(super) fn runner_var_assigned(&self, name: &str) -> bool {
        self.env_mapping_unknown
            || self.names.contains(name)
            || self.tainted_runner_vars.contains(name)
    }

    pub(super) fn mark_assigned(&mut self, names: &BTreeSet<String>) {
        self.tainted_runner_vars.extend(names.iter().cloned());
    }

    pub(super) fn literal_backslash(&self) -> bool {
        self.literal_backslash
    }

    pub(super) fn mark_mutated(&mut self) {
        self.mutated = true;
    }

    pub(super) fn with_assignments(&self, words: &[Word], at: usize) -> Self {
        // A shell that a command starts is a Bourne one.
        let mut child = self.clone().reading(false);
        if wrapper::environment_uncertain(words, at) {
            child.names.clear();
            child.unknown = true;
            child.env_mapping_unknown = true;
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
