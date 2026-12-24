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
    let Some(program) = template.split_whitespace().next() else {
        return false;
    };
    matches!(
        program.rsplit('/').next().unwrap_or(program),
        "bash" | "sh" | "dash" | "ash" | "zsh" | "ksh"
    )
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
