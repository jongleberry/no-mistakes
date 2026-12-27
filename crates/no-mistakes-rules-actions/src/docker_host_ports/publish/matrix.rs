use super::{commands, lead, UnanalyzableHit};

pub(in crate::docker_host_ports) fn matrix_commands(script: &str) -> Vec<UnanalyzableHit> {
    let compact = crate::docker_host_ports::workspace::compact_github_expressions(script);
    let mut unknown = Vec::new();
    for command in commands(&compact) {
        let lead::PrefixResult::Command { index, .. } = lead::skip_prefix(&command.words) else {
            continue;
        };
        let Some(word) = command.words.get(index) else {
            continue;
        };
        if word.text.to_ascii_lowercase().starts_with("${{matrix.") {
            unknown.push(UnanalyzableHit {
                token: word.text.clone(),
                line: word.line,
                detail: "invokes a computed matrix command, so published host ports cannot be checked. List literal commands in the matrix.".into(),
            });
        }
    }
    unknown
}
