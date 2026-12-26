use super::super::BaseDir;
use super::types::{Extracted, PathMatch};
use no_mistakes_actions_engine::shell_words;
use no_mistakes_rule_kernel::validate_options::ConfigPath;
use regex::{Captures, Regex};
use serde_yaml::Value;
use std::borrow::Cow;
use std::sync::LazyLock;

mod command;
mod folder;
mod guard;
mod scripts;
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
    /// The selector's own folder is only known when the command runs.
    Dynamic { at: ConfigPath, selector: String },
    /// A written-out selector after a dynamic word that may name a script.
    AfterDynamic {
        reference: Extracted,
        folder: Option<String>,
        before: String,
    },
}

pub fn workspace_filters(document: &Value) -> Vec<WorkspaceFilter> {
    let mut filters: Vec<_> = scripts::run_scripts(document)
        .into_iter()
        .flat_map(|(at, script, folder)| workspace_filters_in_script(&at, script, folder))
        .collect();
    let references = filters.iter_mut().filter_map(|filter| match filter {
        WorkspaceFilter::FromRoot(reference) | WorkspaceFilter::Elsewhere { reference, .. } => {
            Some(reference)
        }
        WorkspaceFilter::Dynamic { .. } | WorkspaceFilter::AfterDynamic { .. } => None,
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
        let collapsed = shell_words::bash_bounds::collapse_substitutions(&command_text);
        let commands = shell_words::commands(&collapsed.text).commands;
        let words = commands.first().map_or(&[][..], |words| &words[1..]);
        let arguments = command::arguments(words);
        let mut start = folder::at(source, pnpm_start, folder.clone());
        if let Some(option) = arguments.folder {
            let option = collapsed.restore(option);
            start = folder::enter(start.as_deref(), &option);
        }
        for word in arguments.selectors {
            let before = word.after_dynamic.map(|text| collapsed.restore(text));
            let path = match selector::classify(word.text, word.dynamic, word.unquoted_brace) {
                selector::Target::Ignore => continue,
                selector::Target::Dynamic => {
                    let selector_text = collapsed.restore(word.text);
                    if !guard::is_guarded(source, pnpm_start, &selector_text) {
                        filters.push(WorkspaceFilter::Dynamic {
                            at: at.clone(),
                            selector: selector_text.into_owned(),
                        });
                    }
                    continue;
                }
                selector::Target::Path(path) => collapsed.restore(path),
            };
            let selector_text = collapsed.restore(word.text);
            if guard::is_guarded(source, pnpm_start, &path)
                || (before.is_some() && guard::is_guarded(source, pnpm_start, &selector_text))
            {
                continue;
            }
            let reference = Extracted {
                at: at.clone(),
                label: None,
                matching: PathMatch::folder(path.contains(['*', '?', '{'])),
                base_dir: BaseDir::Root,
                value: path.into_owned(),
            };
            filters.push(match (before, &start) {
                (Some(before), folder) => WorkspaceFilter::AfterDynamic {
                    reference,
                    folder: folder.clone(),
                    before: before.into_owned(),
                },
                (None, Some(folder)) if folder.is_empty() => WorkspaceFilter::FromRoot(reference),
                (None, folder) => WorkspaceFilter::Elsewhere {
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
