use super::super::BaseDir;
use super::types::{Extracted, PathMatch};
use no_mistakes_rule_kernel::validate_options::ConfigPath;
use no_mistakes_rules_actions::shell_words;
use regex::{Captures, Regex};
use serde_yaml::Value;
use std::borrow::Cow;
use std::sync::LazyLock;

mod command;
mod folder;
mod guard;
mod selector;

/// What may stand between the start of a command and `pnpm`.
static INVOCATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?:[A-Za-z_][A-Za-z0-9_]*=[^\s]+)\s+)*(?:(?:then\s+|command(?:\s+--)?\s+)|env(?:\s+(?:-[A-Za-z]+|--[A-Za-z-]+(?:=[^\s]+)?|[A-Za-z_][A-Za-z0-9_]*=[^\s]+))*\s+)?pnpm$",
    )
    .expect("pnpm invocation pattern is valid")
});
static EXPRESSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)\$\{\{\s*(?:([\w.-]+)\s*\}\}|.*?\}\})")
        .expect("GitHub expression pattern is valid")
});

/// A folder that a pnpm selector names.
pub enum WorkspaceFilter {
    /// The command starts in the repository root.
    FromRoot(Extracted),
    /// The command starts in `folder`, or in one that is not known.
    Elsewhere {
        reference: Extracted,
        folder: Option<String>,
    },
    /// The selector is only known when the command runs.
    Dynamic { at: ConfigPath, selector: String },
}

pub fn workspace_filters(document: &Value) -> Vec<WorkspaceFilter> {
    let mut filters: Vec<_> = run_scripts(document)
        .into_iter()
        .flat_map(|(at, script, folder)| workspace_filters_in_script(&at, script, folder))
        .collect();
    let references = filters.iter_mut().filter_map(|filter| match filter {
        WorkspaceFilter::FromRoot(reference) | WorkspaceFilter::Elsewhere { reference, .. } => {
            Some(reference)
        }
        WorkspaceFilter::Dynamic { .. } => None,
    });
    for (index, reference) in references.enumerate() {
        reference.label = Some(format!("pnpm filter {index}"));
    }
    filters
}

/// Makes each `${{ }}` expression one shell word.
fn join_expressions(source: &str) -> Cow<'_, str> {
    EXPRESSION.replace_all(source, |found: &Captures<'_>| {
        let name = found.get(1).map_or("...", |name| name.as_str());
        format!("${{{{{name}}}}}")
    })
}

fn workspace_filters_in_script(
    at: &ConfigPath,
    source: &str,
    folder: Option<String>,
) -> Vec<WorkspaceFilter> {
    let source = &*join_expressions(source);
    let mut filters = Vec::new();
    for (pnpm_start, name) in source.match_indices("pnpm") {
        if !is_pnpm_invocation(source, pnpm_start + name.len()) {
            continue;
        }
        let command_text = shell_words::bash_bounds::command_slice(source, pnpm_start);
        let commands = shell_words::commands(&command_text).commands;
        let words = commands.first().map_or(&[][..], |words| &words[1..]);
        let arguments = command::arguments(words);
        let mut start = folder::at(source, pnpm_start, folder.clone());
        if let Some(option) = arguments.folder {
            start = folder::enter(start.as_deref(), option);
        }
        for word in arguments.selectors {
            let path = match selector::classify(word.text, word.dynamic) {
                selector::Target::Ignore => continue,
                selector::Target::Dynamic => {
                    if !guard::is_guarded(source, pnpm_start, word.text) {
                        let selector = word.text.to_string();
                        filters.push(WorkspaceFilter::Dynamic {
                            at: at.clone(),
                            selector,
                        });
                    }
                    continue;
                }
                selector::Target::Path(path) if word.after_dynamic => {
                    if !guard::is_guarded(source, pnpm_start, word.text)
                        && !guard::is_guarded(source, pnpm_start, path)
                    {
                        filters.push(WorkspaceFilter::Dynamic {
                            at: at.clone(),
                            selector: word.text.to_string(),
                        });
                    }
                    continue;
                }
                selector::Target::Path(path) => path,
            };
            if guard::is_guarded(source, pnpm_start, path) {
                continue;
            }
            let reference = Extracted {
                at: at.clone(),
                label: None,
                matching: PathMatch::folder(path.contains(['*', '?', '{'])),
                base_dir: BaseDir::Root,
                value: path.to_string(),
            };
            filters.push(match &start {
                Some(folder) if folder.is_empty() => WorkspaceFilter::FromRoot(reference),
                folder => WorkspaceFilter::Elsewhere {
                    reference,
                    folder: folder.clone(),
                },
            });
        }
    }
    filters
}

fn is_pnpm_invocation(source: &str, pnpm_end: usize) -> bool {
    let prefix = &source[..pnpm_end];
    let command_start = prefix
        .char_indices()
        .rev()
        .find_map(|(offset, character)| match character {
            ';' | '|' | '&' => Some(offset + character.len_utf8()),
            '\n' if !prefix[..offset].trim_end().ends_with('\\') => {
                Some(offset + character.len_utf8())
            }
            _ => None,
        })
        .unwrap_or(0);
    source[pnpm_end..].starts_with(char::is_whitespace)
        && INVOCATION.is_match(source[command_start..pnpm_end].trim_start())
}

/// Every script with its config path and the folder it starts in.
fn run_scripts(document: &Value) -> Vec<(ConfigPath, &str, Option<String>)> {
    let mut scripts = Vec::new();
    if let Some(jobs) = document.get("jobs").and_then(Value::as_mapping) {
        let workflow_folder = default_folder(document);
        for (name, job) in jobs {
            let at = ConfigPath::default()
                .key("jobs")
                .key(name.as_str().unwrap_or_default());
            scripts.extend(step_scripts(
                &at,
                job,
                default_folder(job).or(workflow_folder),
            ));
        }
    }
    if let Some(runs) = document.get("runs") {
        scripts.extend(step_scripts(&ConfigPath::default().key("runs"), runs, None));
    }
    scripts
}

fn step_scripts<'a>(
    at: &ConfigPath,
    value: &'a Value,
    default_folder: Option<&str>,
) -> Vec<(ConfigPath, &'a str, Option<String>)> {
    value
        .get("steps")
        .and_then(Value::as_sequence)
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(index, step)| {
            let script = step.get("run")?.as_str()?;
            let folder = folder::setting(step).or(default_folder).unwrap_or(".");
            let path = at.clone().key("steps").index(index).key("run");
            Some((
                path,
                script,
                folder::enter(Some(""), &join_expressions(folder)),
            ))
        })
        .collect()
}

fn default_folder(value: &Value) -> Option<&str> {
    folder::setting(value.get("defaults")?.get("run")?)
}
