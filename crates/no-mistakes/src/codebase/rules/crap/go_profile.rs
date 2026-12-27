use super::{relative_slash_path, BTreeMap, Path, PathBuf, SourceStore};
use crate::codebase::lang_frontends::go_folder_import_path;

pub(super) fn resolver<'a>(
    root: &'a Path,
    selected: &'a [PathBuf],
    sources: &'a SourceStore,
) -> impl Fn(&str) -> Option<String> + 'a {
    let go_files = std::cell::OnceCell::new();
    move |file: &str| {
        let files = go_files.get_or_init(|| paths(root, selected, sources));
        files
            .get(file)
            .cloned()
            .unwrap_or_else(|| Some(file.to_owned()))
    }
}

/// Index only selected Go files. The nearest go.mod owns a package even when
/// another module lives at the repository root. Duplicate import paths cannot
/// supply reliable coverage for either local copy.
fn paths(
    root: &Path,
    selected: &[PathBuf],
    sources: &SourceStore,
) -> BTreeMap<String, Option<String>> {
    let mut folders = BTreeMap::new();
    let mut paths = BTreeMap::new();
    for file in selected
        .iter()
        .filter(|file| file.extension().is_some_and(|ext| ext == "go"))
    {
        let (Some(folder), Some(name)) = (file.parent(), file.file_name().and_then(|n| n.to_str()))
        else {
            continue;
        };
        let Some(package) = folders
            .entry(folder)
            .or_insert_with(|| go_folder_import_path(folder, root, sources, &mut Vec::new()))
        else {
            continue;
        };
        let local = relative_slash_path(root, file);
        paths
            .entry(format!("{package}/{name}"))
            .and_modify(|path: &mut Option<String>| {
                if path.as_ref() != Some(&local) {
                    *path = None;
                }
            })
            .or_insert(Some(local));
    }
    paths
}
