use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::RuleSources;
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod metadata;
#[cfg(test)]
mod metadata_tests;
use metadata::action_directory_valid;

#[derive(Clone, Copy, Eq, PartialEq)]
#[doc(hidden)]
pub enum LocalActionKind {
    Docker,
    Other,
}

#[derive(Default)]
#[doc(hidden)]
pub struct LocalActionCatalog(BTreeMap<String, LocalActionKind>);

impl LocalActionCatalog {
    #[doc(hidden)]
    pub fn non_docker(actions: BTreeSet<String>) -> Self {
        Self(
            actions
                .into_iter()
                .map(|action| (action, LocalActionKind::Other))
                .collect(),
        )
    }

    pub(super) fn kind(&self, directory: &str) -> Option<LocalActionKind> {
        self.0.get(directory).copied()
    }
}

#[doc(hidden)]
pub fn catalog(
    root: &Path,
    tracked_paths: &[PathBuf],
    sources: &impl RuleSources,
) -> LocalActionCatalog {
    let tracked = tracked_paths
        .iter()
        .map(|path| relative_slash_path(root, path))
        .collect::<BTreeSet<_>>();
    let mut descriptor_paths = BTreeMap::<String, (bool, &PathBuf)>::new();
    for path in tracked_paths {
        let name = path
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or_default();
        if !matches!(name, "action.yml" | "action.yaml") {
            continue;
        }
        let directory = relative_slash_path(
            root,
            path.parent()
                .expect("action metadata has a parent directory"),
        );
        let preferred = name == "action.yml";
        descriptor_paths
            .entry(directory)
            .and_modify(|(current_preferred, current)| {
                if preferred && !*current_preferred {
                    *current_preferred = true;
                    *current = path;
                }
            })
            .or_insert((preferred, path));
    }
    let descriptors = descriptor_paths
        .into_iter()
        .filter_map(|(directory, (_, path))| {
            // Omitting an unreadable action marks it unavailable so later steps fail closed.
            // ast-grep-ignore: no-discarded-source-read
            let source = sources.read_path(path).ok()?;
            let metadata = serde_yaml::from_str(&source).ok()?;
            Some((directory, metadata))
        })
        .collect::<BTreeMap<_, _>>();
    let mut cache = BTreeMap::new();
    LocalActionCatalog(
        descriptors
            .iter()
            .filter(|(directory, _)| {
                action_directory_valid(
                    directory,
                    &descriptors,
                    &tracked,
                    &mut BTreeSet::new(),
                    &mut cache,
                )
            })
            .map(|(directory, metadata)| {
                let kind = if metadata
                    .get("runs")
                    .and_then(|runs| runs.get("using"))
                    .and_then(Value::as_str)
                    == Some("docker")
                {
                    LocalActionKind::Docker
                } else {
                    LocalActionKind::Other
                };
                (directory.clone(), kind)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests;
