use super::{FxHashMap, Path, PathBuf};

pub(super) fn route_stem(file: &Path) -> Option<&str> {
    let ext = file.extension()?.to_str()?;
    matches!(ext, "tsx" | "ts" | "jsx" | "js")
        .then(|| file.file_stem()?.to_str())
        .flatten()
}

pub(super) fn boundary<'a>(
    file: &Path,
    apps: &[PathBuf],
    loading: &FxHashMap<&Path, &'a Path>,
) -> Option<&'a Path> {
    let parent = file.parent()?;
    let start = match route_stem(file)? {
        "page" => parent,
        // The segment layout wraps its own loading boundary.
        "layout" => parent.parent()?,
        _ => return None,
    };
    // A public folder can expose the same page in two apps. Search from
    // the page outward, stopping at the outermost app that routes it.
    let app = apps
        .iter()
        .filter(|dir| {
            parent
                .strip_prefix(dir)
                .is_ok_and(|rel| !no_mistakes_playwright::routes::private_app_folder(rel))
        })
        .min_by_key(|dir| dir.as_os_str().len())?;
    start
        .ancestors()
        .take_while(|dir| dir.starts_with(app))
        .find_map(|dir| loading.get(dir).copied())
}
