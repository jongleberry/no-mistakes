use super::super::BaseDir;
use super::types::{Extracted, PathMatch};
use no_mistakes_rules_actions::shell_words;
use regex::Regex;
use serde_yaml::Value;
use std::sync::LazyLock;

mod command;
mod selector;

/// What may stand between the start of a command and `pnpm`.
static INVOCATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?:[A-Za-z_][A-Za-z0-9_]*=[^\s]+)\s+)*(?:(?:then\s+|command(?:\s+--)?\s+)|env(?:\s+(?:-[A-Za-z]+|--[A-Za-z-]+(?:=[^\s]+)?|[A-Za-z_][A-Za-z0-9_]*=[^\s]+))*\s+)?pnpm$",
    )
    .expect("pnpm invocation pattern is valid")
});
static EXPRESSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)\$\{\{.*?\}\}").expect("GitHub expression pattern is valid"));

pub fn workspace_filters(document: &Value) -> Vec<Extracted> {
    run_scripts(document)
        .into_iter()
        .flat_map(workspace_filters_in_script)
        .enumerate()
        .map(|(index, mut extracted)| {
            extracted.field = format!("pnpm filter {index}");
            extracted
        })
        .collect()
}

fn workspace_filters_in_script(source: &str) -> Vec<Extracted> {
    // One word without spaces, which the shell lexer marks as dynamic.
    let source = &*EXPRESSION.replace_all(source, "$$");
    let mut extracted = Vec::new();
    for (pnpm_start, name) in source.match_indices("pnpm") {
        if !is_pnpm_invocation(source, pnpm_start + name.len()) {
            continue;
        }
        let commands = shell_words::commands(&source[pnpm_start..]).commands;
        let arguments = commands.first().map_or(&[][..], |words| &words[1..]);
        for selector in command::selectors(arguments) {
            let Some(path) = selector::path(selector) else {
                continue;
            };
            if is_guarded(source, pnpm_start, path) {
                continue;
            }
            extracted.push(Extracted {
                field: String::new(),
                matching: PathMatch::from(path.contains(['*', '?', '{'])),
                base_dir: BaseDir::Root,
                value: path.to_string(),
            });
        }
    }
    extracted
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

/// The scripts that run in the repository root, where the paths start.
fn run_scripts(document: &Value) -> Vec<&str> {
    let mut scripts = Vec::new();
    if let Some(jobs) = document.get("jobs").and_then(Value::as_mapping) {
        let workflow_folder = default_folder(document);
        for job in jobs.values() {
            scripts.extend(root_scripts(job, default_folder(job).or(workflow_folder)));
        }
    }
    if let Some(runs) = document.get("runs") {
        scripts.extend(root_scripts(runs, None));
    }
    scripts
}

fn root_scripts<'a>(value: &'a Value, default_folder: Option<&str>) -> Vec<&'a str> {
    value
        .get("steps")
        .and_then(Value::as_sequence)
        .into_iter()
        .flatten()
        .filter(|step| {
            working_directory(step)
                .or(default_folder)
                .is_none_or(is_repository_root)
        })
        .filter_map(|step| step.get("run").and_then(Value::as_str))
        .collect()
}

fn default_folder(value: &Value) -> Option<&str> {
    working_directory(value.get("defaults")?.get("run")?)
}

fn working_directory(value: &Value) -> Option<&str> {
    value.get("working-directory")?.as_str()
}

fn is_repository_root(folder: &str) -> bool {
    let folder = folder.replace(char::is_whitespace, "");
    matches!(
        folder.trim_end_matches('/'),
        "" | "." | "${{github.workspace}}"
    )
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
