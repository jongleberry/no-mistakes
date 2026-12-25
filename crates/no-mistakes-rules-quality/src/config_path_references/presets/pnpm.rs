use super::super::BaseDir;
use super::types::{Extracted, PathMatch};
use no_mistakes_rules_actions::shell_words;
use regex::{Captures, Regex};
use serde_yaml::Value;
use std::borrow::Cow;
use std::sync::LazyLock;

mod command;
mod folder;
mod selector;
mod slice;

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
    Dynamic(String),
}

pub fn workspace_filters(document: &Value) -> Vec<WorkspaceFilter> {
    let mut filters: Vec<_> = run_scripts(document)
        .into_iter()
        .flat_map(|(script, folder)| workspace_filters_in_script(script, folder))
        .collect();
    let references = filters.iter_mut().filter_map(|filter| match filter {
        WorkspaceFilter::FromRoot(reference) | WorkspaceFilter::Elsewhere { reference, .. } => {
            Some(reference)
        }
        WorkspaceFilter::Dynamic(_) => None,
    });
    for (index, reference) in references.enumerate() {
        reference.field = format!("pnpm filter {index}");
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

fn workspace_filters_in_script(source: &str, folder: Option<String>) -> Vec<WorkspaceFilter> {
    let source = &*join_expressions(source);
    let mut filters = Vec::new();
    for (pnpm_start, name) in source.match_indices("pnpm") {
        if !is_pnpm_invocation(source, pnpm_start + name.len()) {
            continue;
        }
        let command_text = slice::command_slice(source, pnpm_start);
        let commands = shell_words::commands(&command_text).commands;
        let words = commands.first().map_or(&[][..], |words| &words[1..]);
        let arguments = command::arguments(words);
        let mut start = folder::after(&source[..pnpm_start], folder.clone());
        if let Some(option) = arguments.folder {
            start = folder::enter(start.as_deref(), option);
        }
        for word in arguments.selectors {
            if word.dynamic {
                if selector::names_folder(word.text) && !is_guarded(source, pnpm_start, word.text) {
                    filters.push(WorkspaceFilter::Dynamic(word.text.to_string()));
                }
                continue;
            }
            let Some(path) = selector::path(word.text) else {
                continue;
            };
            if is_guarded(source, pnpm_start, path) {
                continue;
            }
            let reference = Extracted {
                field: String::new(),
                matching: PathMatch::from(path.contains(['*', '?', '{'])),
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

/// Every script with the folder it starts in.
fn run_scripts(document: &Value) -> Vec<(&str, Option<String>)> {
    let mut scripts = Vec::new();
    if let Some(jobs) = document.get("jobs").and_then(Value::as_mapping) {
        let workflow_folder = default_folder(document);
        for job in jobs.values() {
            scripts.extend(step_scripts(job, default_folder(job).or(workflow_folder)));
        }
    }
    if let Some(runs) = document.get("runs") {
        scripts.extend(step_scripts(runs, None));
    }
    scripts
}

fn step_scripts<'a>(
    value: &'a Value,
    default_folder: Option<&str>,
) -> Vec<(&'a str, Option<String>)> {
    let steps = value.get("steps").and_then(Value::as_sequence);
    steps
        .into_iter()
        .flatten()
        .filter_map(|step| {
            let script = step.get("run")?.as_str()?;
            let folder = folder::setting(step).or(default_folder).unwrap_or(".");
            Some((script, folder::enter(Some(""), &join_expressions(folder))))
        })
        .collect()
}

fn default_folder(value: &Value) -> Option<&str> {
    folder::setting(value.get("defaults")?.get("run")?)
}

fn is_guarded(source: &str, pnpm_start: usize, path: &str) -> bool {
    if path.contains('*') || path.contains('?') || path.contains('{') {
        return false;
    }
    let normalized = path.trim_start_matches("./");
    let escaped = regex::escape(normalized);
    let directory = format!(r#"(?:\./)?{escaped}"#);
    let file = format!(r#"(?:\./)?{escaped}(?:/package\.json)?"#);
    let patterns = [
        format!(r#"\[\[?\s+-f\s+[\"']?{file}[\"']?\s*\]\]?"#),
        format!(r#"\[\[?\s+-d\s+[\"']?{directory}[\"']?\s*\]\]?"#),
        format!(r#"test\s+-f\s+[\"']?{file}[\"']?"#),
        format!(r#"test\s+-d\s+[\"']?{directory}[\"']?"#),
    ];
    patterns.iter().any(|pattern| {
        let guard = Regex::new(pattern).expect("pnpm filter guard pattern is valid");
        let guarded = guard.find_iter(&source[..pnpm_start]).any(|matched| {
            let after_guard = &source[matched.end()..pnpm_start];
            // `test -d path; pnpm …` is not conditional. The guard controls
            // this pnpm invocation only through shell `&&` or an unclosed if.
            after_guard.trim().trim_end_matches('\\').trim() == "&&"
                || (source[..matched.start()].trim_end().ends_with("if")
                    && after_guard.contains("then")
                    && !after_guard.contains("fi"))
        });
        guarded
    })
}
