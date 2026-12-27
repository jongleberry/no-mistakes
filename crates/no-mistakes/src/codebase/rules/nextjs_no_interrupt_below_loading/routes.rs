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
    let app = apps
        .iter()
        .filter(|dir| parent.starts_with(dir))
        .max_by_key(|dir| dir.as_os_str().len())?;
    if no_mistakes_playwright::routes::private_app_folder(parent.strip_prefix(app).ok()?) {
        return None;
    }
    start
        .ancestors()
        .take_while(|dir| dir.starts_with(app))
        .find_map(|dir| loading.get(dir).copied())
}
