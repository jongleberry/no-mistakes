//! Shell-template classification for Bourne-compatible workflow steps.

use crate::download_integrity::words::is_assignment;
use crate::launchers::{launcher, Step};
use serde_yaml::{Mapping, Value};

/// Whether a `run:` step is read by a Bourne shell: its `shell`, or the default
/// of the job or workflow, or else what its runner starts.
pub fn is_bourne_step(shell: Option<&str>, assume_bourne: bool) -> bool {
    shell.map_or(assume_bourne, is_bourne_shell)
}

/// What a step with no `shell` gets on the runner of `job`.
pub fn assume_bourne(job: &Mapping) -> bool {
    !job.get(Value::String("runs-on".to_owned()))
        .is_some_and(unknown_or_windows_runner)
}

pub fn is_bourne_shell(template: &str) -> bool {
    let mut words = template.split_whitespace();
    let program = match words.next().map(file_name) {
        Some("env") => started_by_env(words),
        program => program,
    };
    matches!(
        program,
        Some("bash" | "sh" | "dash" | "ash" | "zsh" | "ksh")
    )
}

/// The program that `env` starts after its own options and assignments.
fn started_by_env<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let env = launcher("env")?;
    while let Some(word) = words.next() {
        // The words after `-S` are the command that it splits.
        if is_assignment(word) || matches!(word, "-S" | "--split-string") {
            continue;
        }
        match env.step(word) {
            Step::Option(1) => {}
            // The option's value is the next word.
            Step::Option(_) => {
                words.next();
            }
            Step::Command => return Some(file_name(word)),
            Step::Unknown => return None,
        }
    }
    None
}

fn file_name(program: &str) -> &str {
    program.rsplit('/').next().unwrap_or(program)
}

fn unknown_or_windows_runner(labels: &Value) -> bool {
    if let Some(label) = labels.as_str() {
        let label = label.to_ascii_lowercase();
        return label == "windows" || label.starts_with("windows-") || label.contains("${{");
    }
    if let Some(labels) = labels.as_sequence() {
        return labels.iter().any(unknown_or_windows_runner);
    }
    labels.get("labels").is_some_and(unknown_or_windows_runner)
        || labels
            .get("group")
            .and_then(Value::as_str)
            .is_some_and(|group| group.contains("${{"))
}

#[cfg(test)]
mod tests;
