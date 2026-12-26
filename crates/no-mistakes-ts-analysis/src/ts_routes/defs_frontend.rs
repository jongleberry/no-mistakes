use std::path::{Path, PathBuf};

const PAGE_STEMS: &[&str] = &["page"];
const PAGE_EXTS: &[&str] = &["tsx", "ts", "jsx", "js"];

/// Walk `frontend_root` (absolute path) and return `(file_path, route_pattern)` pairs
/// for all `page.{tsx,ts,jsx,js}` files.
///
/// Requires `crate::hooks::register_hooks` for path discovery; standalone callers
/// without hooks should pass discovered paths to `collect_frontend_routes_from_files`.
pub fn collect_frontend_routes_with_files(frontend_root: &Path) -> Vec<(PathBuf, String)> {
    let files: Vec<PathBuf> = crate::hooks::discover_visible_paths(frontend_root)
        .into_iter()
        .filter(|path| path.is_file())
        .collect();
    collect_frontend_routes_from_files(frontend_root, &files)
}

/// Collect frontend routes from an already-discovered file list.
pub fn collect_frontend_routes_from_files(
    frontend_root: &Path,
    files: &[PathBuf],
) -> Vec<(PathBuf, String)> {
    let mut routes = Vec::new();

    for path in files.iter().filter(|path| path.starts_with(frontend_root)) {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");

        if !PAGE_STEMS.contains(&stem) || !PAGE_EXTS.contains(&ext) {
            continue;
        }

        if let Ok(relative) = path.strip_prefix(frontend_root) {
            routes.push((path.clone(), path_to_route_pattern(relative)));
        }
    }

    routes.sort_by(|a, b| a.1.cmp(&b.1));
    routes
}

/// Walk `frontend_root` and return all route patterns derived from page files.
pub fn collect_frontend_routes(frontend_root: &Path) -> Vec<String> {
    collect_frontend_routes_with_files(frontend_root)
        .into_iter()
        .map(|(_, p)| p)
        .collect()
}

/// Translate a relative path (relative to `frontend_root`) to a route pattern.
/// E.g. `"(user)/user/[idOrUsername]/page.tsx"` → `"/user/:idOrUsername"`
pub fn path_to_route_pattern(relative: &Path) -> String {
    let dir: PathBuf = relative
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default();

    let mut segments: Vec<String> = Vec::new();

    for component in dir.components() {
        use std::path::Component;
        let seg = match component {
            Component::Normal(s) => s.to_str().unwrap_or(""),
            _ => continue,
        };

        let seg = strip_intercepting_prefix(seg, &mut segments);
        if should_skip_segment(seg) {
            continue;
        }

        if seg.starts_with("[[...") && seg.ends_with("]]") {
            segments.push("**".to_string());
            continue;
        }

        if seg.starts_with("[...") && seg.ends_with(']') {
            segments.push("*".to_string());
            continue;
        }

        if seg.starts_with('[') && seg.ends_with(']') {
            let param = &seg[1..seg.len() - 1];
            segments.push(format!(":{}", param));
            continue;
        }

        segments.push(seg.to_string());
    }

    if segments.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", segments.join("/"))
    }
}

fn should_skip_segment(seg: &str) -> bool {
    (seg.starts_with('(') && seg.ends_with(')')) || seg.starts_with('@') || seg.starts_with('_')
}

fn split_intercepting_prefix(seg: &str) -> Option<(Option<usize>, &str)> {
    for (prefix, levels) in [
        ("(...)", None),
        ("(..)(..)", Some(2)),
        ("(..)", Some(1)),
        ("(.)", Some(0)),
    ] {
        if let Some(rest) = seg.strip_prefix(prefix) {
            return (!rest.is_empty()).then_some((levels, rest));
        }
    }
    None
}

pub fn has_intercepting_prefix(seg: &str) -> bool {
    split_intercepting_prefix(seg).is_some()
}

/// Return the owning directory relative to `frontend_root` for an intercepted
/// App Router page file, preserving outer layout segments and route groups
/// above the immediate `@slot` and stopping before the first intercepting
/// segment.
pub fn intercepting_owner_dir(relative: &Path) -> Option<PathBuf> {
    use std::path::Component;
    let mut parts = Vec::new();
    let mut found = false;
    for component in relative.parent()?.components() {
        let Component::Normal(os) = component else {
            continue;
        };
        let seg = os.to_str()?;
        if has_intercepting_prefix(seg) {
            found = true;
            break;
        }
        parts.push((os, seg));
    }
    if !found {
        return None;
    }
    let mut end = parts.len();
    while end > 0 && parts[end - 1].1.starts_with('(') && parts[end - 1].1.ends_with(')') {
        end -= 1;
    }
    if end > 0 && parts[end - 1].1.starts_with('@') {
        parts.truncate(end - 1);
    }
    Some(parts.into_iter().map(|(os, _)| os).collect())
}

/// Compare two route patterns ignoring dynamic parameter names so
/// `/photo/:photoId` matches `/photo/:id`.
pub fn same_route_shape(a: &str, b: &str) -> bool {
    let mut left = a.split('/').filter(|seg| !seg.is_empty());
    let mut right = b.split('/').filter(|seg| !seg.is_empty());
    loop {
        match (left.next(), right.next()) {
            (None, None) => return true,
            (Some(l), Some(r)) if l == r || (l.starts_with(':') && r.starts_with(':')) => {}
            _ => return false,
        }
    }
}

pub(crate) fn strip_intercepting_prefix<'a>(seg: &'a str, segments: &mut Vec<String>) -> &'a str {
    let Some((levels, rest)) = split_intercepting_prefix(seg) else {
        return seg;
    };
    match levels {
        None => segments.clear(),
        Some(levels) => segments.truncate(segments.len().saturating_sub(levels)),
    }
    rest
}
