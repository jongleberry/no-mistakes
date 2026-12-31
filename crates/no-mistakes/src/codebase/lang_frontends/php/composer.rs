use super::super::facts::owning_package;
use super::super::source_text::{read_manifest, SourceLanguage};
use crate::codebase::ts_source::SourceStore;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct ComposerAutoloads {
    pub namespaces: BTreeMap<Option<String>, BTreeSet<String>>,
    pub unread: Vec<PathBuf>,
}

pub(super) fn read_autoloads(
    roots: &[PathBuf],
    apps: &[String],
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> ComposerAutoloads {
    let mut result = ComposerAutoloads::default();
    for root in roots {
        let composer = crate::config::resolve(root, Path::new("composer.json"));
        if !all_files.iter().any(|path| path == &composer) {
            continue;
        }
        let package = owning_package(&composer, roots, apps);
        match read_manifest(composer, SourceLanguage::Php, sources) {
            Ok(Some(source)) => {
                let namespaces = autoload_namespaces(&source);
                if !namespaces.is_empty() {
                    result
                        .namespaces
                        .entry(package)
                        .or_default()
                        .extend(namespaces);
                }
            }
            Ok(None) => {}
            Err(path) => result.unread.push(path),
        }
    }
    result
}

fn autoload_namespaces(source: &str) -> BTreeSet<String> {
    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(source) else {
        return BTreeSet::new();
    };
    ["autoload", "autoload-dev"]
        .iter()
        .filter_map(|section| manifest.get(section)?.get("psr-4")?.as_object())
        .flat_map(|entries| entries.keys())
        .map(|namespace| {
            let normalized = namespace
                .trim_start_matches('\\')
                .replace('\\', ".")
                .trim_end_matches('.')
                .to_ascii_lowercase();
            if normalized.is_empty() {
                normalized
            } else {
                format!("{normalized}.")
            }
        })
        .collect()
}
