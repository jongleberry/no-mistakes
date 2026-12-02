use crate::codebase::ts_source::SourceStore;
use std::collections::BTreeSet;
use std::path::Path;

mod rust;
mod typescript;

#[derive(Clone, Copy)]
enum Language {
    Rust,
    TypeScriptOrJs,
}

pub(super) fn first_executable_changed_line(
    root: &Path,
    file: &str,
    added: &BTreeSet<u32>,
    fallback_line: u32,
    sources: &SourceStore,
) -> Option<u32> {
    let path = root.join(file);
    let Some(language) = language_for_path(&path) else {
        return Some(fallback_line);
    };
    let Ok(source) = sources.read_path(&path) else {
        return Some(fallback_line);
    };
    let spans = match language {
        Language::Rust => rust::executable_spans(&source),
        Language::TypeScriptOrJs => typescript::executable_spans(&path, source),
    };
    match spans {
        Some(spans) => first_overlapping_line(added, &spans),
        None => Some(fallback_line),
    }
}

fn language_for_path(path: &Path) -> Option<Language> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("rs") => Some(Language::Rust),
        Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs") => {
            Some(Language::TypeScriptOrJs)
        }
        _ => None,
    }
}

fn first_overlapping_line(added: &BTreeSet<u32>, spans: &[(u32, u32)]) -> Option<u32> {
    added
        .iter()
        .copied()
        .find(|&line| spans.iter().any(|&(start, end)| line >= start && line <= end))
}

#[cfg(test)]
mod tests;
