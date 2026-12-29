use super::{LangFactMap, LangFileFacts};
use std::path::{Path, PathBuf};

pub fn configured_roots(root: &Path, entries: &[String]) -> Vec<PathBuf> {
    entries
        .iter()
        .map(|entry| {
            crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
                root,
                Path::new(entry.trim_end_matches('/')),
            ))
        })
        .collect()
}

pub(crate) fn index_parsed_files(mut files: Vec<LangFileFacts>) -> LangFactMap {
    files.sort_by(|left, right| left.path.cmp(&right.path));
    let mut facts = LangFactMap::default();
    for file in files {
        facts.index_file(file);
    }
    facts
}

pub(crate) fn files_under(
    all_files: &[PathBuf],
    roots: &[PathBuf],
    extension: &str,
) -> Vec<PathBuf> {
    if roots.is_empty() {
        return Vec::new();
    }
    all_files
        .iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some(extension))
        .filter(|path| roots.iter().any(|root| path.starts_with(root)))
        .cloned()
        .collect()
}

pub(crate) fn owning_package<'a>(
    path: &'a Path,
    roots: &'a [PathBuf],
    names: &'a [String],
) -> Option<String> {
    roots
        .iter()
        .zip(names.iter())
        .filter(|(root, _)| path.starts_with(root))
        .max_by_key(|(root, _)| root.components().count())
        .map(|(_, name)| name.trim_end_matches('/').to_string())
}
