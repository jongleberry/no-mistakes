use super::flags::basename;
use super::publish::{lead, wrappers};
use super::shell::{commands_with_substitutions, Word};

mod flags_scan;
mod mounts;
mod shell_operand;
use flags_scan::scan_flags;
use shell_operand::opaque_shell_operand;

#[derive(Debug)]
pub(super) struct WorkspaceHit {
    pub(super) line: usize,
    pub(super) kind: WorkspaceHitKind,
}

#[derive(Debug)]
pub(super) enum WorkspaceHitKind {
    /// `spec` is the whole flag value; `source` is the host path parsed from it.
    MissingUser {
        spec: String,
        source: String,
    },
    Unanalyzable {
        token: String,
        detail: String,
    },
}

impl WorkspaceHit {
    fn missing(spec: String, source: String, line: usize) -> Self {
        Self {
            line,
            kind: WorkspaceHitKind::MissingUser { spec, source },
        }
    }
    fn unknown(line: usize, token: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            line,
            kind: WorkspaceHitKind::Unanalyzable {
                token: token.into(),
                detail: detail.into(),
            },
        }
    }
}

pub(super) fn workspace_hits(script: &str, custom_working_dir: bool) -> Vec<WorkspaceHit> {
    let script = compact_github_expressions(script);
    let mut hits = Vec::new();
    let mut directory_changed = false;
    for command in commands_with_substitutions(&script) {
        let (cmd_hits, wrapper_changed_dir) = command_hits(&command.words, custom_working_dir);
        for mut hit in cmd_hits {
            if directory_changed || custom_working_dir || wrapper_changed_dir {
                if let WorkspaceHitKind::MissingUser { spec, source } = &hit.kind {
                    if !fixed_workspace_source(source) {
                        hit = WorkspaceHit::unknown(
                            hit.line,
                            spec.clone(),
                            "uses a current-directory bind mount where the step working directory is custom or may have changed, so whether the source is the workspace cannot be proven. Use `$GITHUB_WORKSPACE` or `${{ github.workspace }}` explicitly.".to_string(),
                        );
                    }
                }
            }
            hits.push(hit);
        }
        if changes_directory(&command.words) {
            directory_changed = true;
        }
    }
    hits.sort_by_key(|hit| hit.line);
    hits
}

fn changes_directory(words: &[Word]) -> bool {
    words
        .iter()
        .any(|word| matches!(word.text.as_str(), "cd" | "pushd" | "popd"))
}

fn fixed_workspace_source(source: &str) -> bool {
    source.starts_with("$GITHUB_WORKSPACE")
        || source.starts_with("${GITHUB_WORKSPACE}")
        || source.starts_with("${{github.workspace}}")
}

fn compact_github_expressions(script: &str) -> String {
    let mut out = String::with_capacity(script.len());
    let mut rest = script;
    while let Some(start) = rest.find("${{") {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let Some(end) = after.find("}}").filter(|end| !after[..*end].contains('\n')) else {
            out.push_str(after);
            return out;
        };
        out.push_str(
            &after[..end + 2]
                .chars()
                .filter(|ch| !ch.is_whitespace())
                .collect::<String>(),
        );
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

fn command_hits(words: &[Word], custom_working_dir: bool) -> (Vec<WorkspaceHit>, bool) {
    let (index, changed_dir) = match lead::skip_prefix(words) {
        lead::PrefixResult::NoCommand => return (Vec::new(), false),
        lead::PrefixResult::Unread {
            wrapper,
            token,
            line,
            token_index,
        } => {
            if !lead::unread_hides_target(words, token_index, wrapper, token, false)
                && lead::unread_hides_target(words, token_index, wrapper, token, true)
            {
                return (
                    vec![WorkspaceHit::unknown(
                        line,
                        token,
                        format!(
                            "uses unread `{wrapper}` wrapper option `{token}`, so a Docker workspace bind mount cannot be ruled out. Write literal wrapper options or invoke Docker directly."
                        ),
                    )],
                    false,
                );
            }
            return (Vec::new(), false);
        }
        lead::PrefixResult::Command { index, changed_dir } => (index, changed_dir),
    };
    if let Some((line, token)) = opaque_shell_operand(words, index) {
        return (
            vec![WorkspaceHit::unknown(
                line,
                token,
                "passes a dynamic or unsupported script to a shell or `eval`, so a Docker workspace bind mount cannot be ruled out. Inline the literal command or run it directly.".to_string(),
            )],
            changed_dir,
        );
    }
    if let Some(operand) = wrappers::shell_operand(words, index) {
        let base = operand.line.saturating_sub(1);
        let script = wrappers::script(words, index, operand);
        let nested = workspace_hits(&script, custom_working_dir || changed_dir)
            .into_iter()
            .map(|mut hit| {
                hit.line += base;
                hit
            })
            .collect();
        return (nested, changed_dir);
    }
    (docker_hits(words, index).unwrap_or_default(), changed_dir)
}

fn docker_hits(words: &[Word], mut index: usize) -> Option<Vec<WorkspaceHit>> {
    let command = words.get(index)?;
    if dynamic_word(command) {
        return Some(vec![WorkspaceHit::unknown(
            command.line,
            command.text.clone(),
            "invokes a dynamic command, so a Docker workspace bind mount cannot be ruled out. Call Docker directly with a literal command name.".to_string(),
        )]);
    }
    let engine = basename(lead::command_text(command.text.as_str()));
    if !matches!(engine, "docker" | "podman" | "nerdctl") {
        return Some(Vec::new());
    }
    index += 1;
    index = lead::skip_globals(words, index);
    if words.get(index).map(|word| word.text.as_str()) == Some("container") {
        index += 1;
    }
    let action = words.get(index)?;
    if dynamic_word(action) {
        return Some(vec![WorkspaceHit::unknown(
            action.line,
            action.text.clone(),
            "uses a dynamic Docker subcommand, so workspace bind mounts cannot be checked. Use a literal `run` or `create` subcommand.".to_string(),
        )]);
    }
    if !matches!(action.text.as_str(), "run" | "create") {
        return Some(Vec::new());
    }
    Some(scan_flags(words, index + 1))
}

fn dynamic_word(word: &Word) -> bool {
    word.dynamic || word.text.contains('$') || word.text.contains('`')
}
