use no_mistakes_ts_analysis::routes as core_routes;
pub use no_mistakes_ts_analysis::routes::Route;
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::{Path, PathBuf};

/// Next.js excludes the whole subtree of a private App Router folder.
pub fn private_app_folder(relative_dir: &Path) -> bool {
    relative_dir
        .iter()
        .any(|part| part.as_encoded_bytes().starts_with(b"_"))
}

pub fn interception_warning(route: &str) -> String {
    format!(
        "Coverage of intercepted route `{route}` is unanalyzable from URLs alone. Test a client-side link from its layout and assert on the intercepted content."
    )
}

/// A hard load only renders the canonical page. An interceptor needs a
/// client-side transition from a matching layout.
pub fn intercepted(relative: &str) -> bool {
    relative.split('/').any(|part| {
        ["(.)", "(..)", "(...)"]
            .iter()
            .any(|prefix| part.starts_with(prefix) && part.len() > prefix.len())
    })
}

pub fn collect_routes(
    frontend_root: &Path,
    visible_paths: &[PathBuf],
    is_file: impl Fn(&Path) -> bool,
) -> Vec<Route> {
    collect_by_stem(frontend_root, visible_paths, "page", is_file)
}

pub fn collect_by_stem(
    frontend_root: &Path,
    visible_paths: &[PathBuf],
    requested: &str,
    is_file: impl Fn(&Path) -> bool,
) -> Vec<Route> {
    let frontend_root = normalize_path(frontend_root);
    let mut routes = visible_paths
        .iter()
        .filter_map(|file| {
            let normalized_file = normalize_path(file);
            let relative = normalized_file.strip_prefix(&frontend_root).ok()?;
            if relative
                .parent()
                .into_iter()
                .flat_map(Path::components)
                .any(|component| {
                    component
                        .as_os_str()
                        .to_str()
                        .is_some_and(|name| name.starts_with('.'))
                })
            {
                return None;
            }
            let stem = relative.file_stem().and_then(|stem| stem.to_str())?;
            let extension = relative
                .extension()
                .and_then(|extension| extension.to_str())?;
            if stem != requested
                || !["tsx", "ts", "jsx", "js"].contains(&extension)
                || !is_file(file)
            {
                return None;
            }
            Some(Route {
                file: file.clone(),
                pattern: core_routes::path_to_route_pattern(relative),
            })
        })
        .collect::<Vec<_>>();
    routes.sort_by(|a, b| a.pattern.cmp(&b.pattern).then_with(|| a.file.cmp(&b.file)));
    routes
}
