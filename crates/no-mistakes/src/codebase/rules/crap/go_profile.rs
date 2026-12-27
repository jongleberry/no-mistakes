use super::{read_lcov, relative_slash_path, BTreeMap, LineCoverage, Path, PathBuf, SourceStore};
use crate::codebase::lang_frontends::go_folder_import_path;
use std::collections::BTreeSet;

pub(super) fn load(
    root: &Path,
    inventory: &[PathBuf],
    sources: &SourceStore,
    inputs: &[String],
) -> LineCoverage {
    let files = std::cell::OnceCell::new();
    let mut unusable = BTreeSet::new();
    let mut coverage = LineCoverage::from_lcov_inputs(
        &no_mistakes_invocation::RepoPath::slash_os_display(root),
        inputs.iter().map(|input| {
            read_lcov(root, input, sources, |file| {
                files
                    .get_or_init(|| Paths::index(root, inventory, sources))
                    .resolve(file, &mut unusable)
            })
        }),
    );
    coverage.mark_unusable(unusable);
    coverage
}

#[derive(Default)]
struct Paths {
    known: BTreeMap<String, BTreeSet<String>>,
    unresolved: BTreeSet<String>,
}

impl Paths {
    fn index(root: &Path, inventory: &[PathBuf], sources: &SourceStore) -> Self {
        let mut folders = BTreeMap::new();
        let mut paths = Self::default();
        for file in inventory
            .iter()
            .filter(|file| file.extension().is_some_and(|ext| ext == "go"))
        {
            let (Some(folder), Some(name)) =
                (file.parent(), file.file_name().and_then(|n| n.to_str()))
            else {
                continue;
            };
            let local = relative_slash_path(root, file);
            paths
                .known
                .entry(local.clone())
                .or_default()
                .insert(local.clone());
            if let Some(package) = folders
                .entry(folder)
                .or_insert_with(|| go_folder_import_path(folder, root, sources, &mut Vec::new()))
            {
                paths
                    .known
                    .entry(format!("{package}/{name}"))
                    .or_default()
                    .insert(local);
            } else {
                paths.unresolved.insert(local);
            }
        }
        paths
    }

    fn resolve(&self, file: &str, unusable: &mut BTreeSet<String>) -> Option<String> {
        if let Some(locals) = self.known.get(file) {
            if locals.len() == 1 {
                return locals.first().cloned();
            }
            unusable.extend(locals.iter().cloned());
            return None;
        }
        // A module above the checked root cannot be read. Never infer hits
        // from a suffix alone or silently assume the matching file is covered.
        for (offset, _) in file.match_indices('/') {
            if let Some(local) = self.unresolved.get(&file[offset + 1..]) {
                unusable.insert(local.clone());
            }
        }
        Some(file.to_owned())
    }
}
