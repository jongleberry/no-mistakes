//! The file that a Dart URI names.
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The package name in each folder's `pubspec.yaml`.
pub(super) struct DartPackages {
    names: BTreeMap<PathBuf, String>,
    /// Each file under the `lib/` of a folder without a package name, by its
    /// path below that `lib/`.
    unnamed: BTreeMap<String, UnnamedFile>,
}

#[derive(Clone)]
pub(super) struct UnnamedFile {
    pub(super) file: String,
    /// Why the `pubspec.yaml` of the package could not be read, if it has one.
    pub(super) unread: Option<String>,
}

/// What a URI leads to, whether or not a file is there.
pub(super) enum DartTarget {
    /// Several packages can have one name.
    Files(Vec<PathBuf>),
    /// No package has the name, but this file could be the one that is meant.
    Unknown(UnnamedFile),
    /// The SDK, or a package outside the repository.
    External,
}

impl DartPackages {
    /// A configured folder can hold several packages, or be a folder inside one,
    /// so every `pubspec.yaml` of the repository counts.
    pub(super) fn read(
        root: &Path,
        all_files: &[PathBuf],
        roots: &[PathBuf],
        sources: &SourceStore,
    ) -> Self {
        let listed: BTreeSet<&Path> = all_files
            .iter()
            .filter(|path| path.file_name().is_some_and(|name| name == "pubspec.yaml"))
            .filter_map(|path| path.parent())
            .collect();
        let folders = roots.iter().map(PathBuf::as_path);
        let folders: BTreeSet<&Path> = folders.chain(listed.iter().copied()).collect();
        let mut names = BTreeMap::new();
        let mut unread = BTreeMap::new();
        for folder in folders {
            match sources.read_path(&folder.join("pubspec.yaml")) {
                Ok(source) => {
                    let name = pubspec_name(&source);
                    names.extend(name.map(|name| (folder.to_path_buf(), name)));
                }
                Err(error) => {
                    // A configured folder need not have one.
                    if listed.contains(folder) {
                        unread.insert(folder, error.to_string());
                    }
                }
            }
        }
        let mut unnamed = BTreeMap::new();
        let dart = |path: &&PathBuf| path.extension().is_some_and(|ext| ext == "dart");
        for path in all_files.iter().filter(dart) {
            let libs = path
                .ancestors()
                .skip(1)
                .filter(|folder| folder.file_name().is_some_and(|name| name == "lib"));
            for lib in libs.filter(|lib| !lib.parent().is_some_and(|at| names.contains_key(at))) {
                unnamed
                    .entry(relative_slash_path(lib, path))
                    .or_insert_with(|| UnnamedFile {
                        file: relative_slash_path(root, path),
                        unread: lib.parent().and_then(|at| unread.get(at).cloned()),
                    });
            }
        }
        Self { names, unnamed }
    }

    pub(super) fn name_of(&self, folder: &Path) -> Option<&str> {
        self.names.get(folder).map(String::as_str)
    }

    pub(super) fn resolve(&self, importer: &Path, uri: &str) -> DartTarget {
        let package = uri.strip_prefix("package:");
        if let Some((name, below)) = package.and_then(|rest| rest.split_once('/')) {
            let own = importer
                .ancestors()
                .find(|folder| self.names.contains_key(*folder))
                .filter(|folder| self.name_of(folder) == Some(name));
            let folders: Vec<&Path> = match own {
                Some(own) => vec![own],
                None => {
                    let named = self.names.iter().filter(|(_, other)| *other == name);
                    named.map(|(folder, _)| folder.as_path()).collect()
                }
            };
            if folders.is_empty() {
                let file = self.unnamed.get(below).cloned();
                return file.map_or(DartTarget::External, DartTarget::Unknown);
            }
            let files = folders
                .into_iter()
                .map(|folder| normalize_path(&folder.join("lib").join(below)));
            return DartTarget::Files(files.collect());
        }
        // `dart:` and every other scheme name no file of the repository.
        match importer.parent() {
            Some(folder) if !uri.contains(':') => {
                DartTarget::Files(vec![normalize_path(&folder.join(uri))])
            }
            _ => DartTarget::External,
        }
    }
}

pub(super) fn pubspec_name(source: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Pubspec {
        name: String,
    }
    serde_yaml::from_str::<Pubspec>(source)
        .ok()
        .map(|pubspec| pubspec.name)
}
