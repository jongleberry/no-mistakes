pub fn join_paths(prefix: &str, path: &str) -> String {
    join_paths_with(prefix, path, clean_path)
}

pub fn join_paths_for_matching(prefix: &str, path: &str) -> String {
    join_paths_with(prefix, path, clean_path_for_matching)
}

fn join_paths_with(prefix: &str, path: &str, clean: fn(&str) -> String) -> String {
    if prefix.is_empty() || prefix == "/" {
        return clean(path);
    }
    if path.is_empty() || path == "/" {
        return clean(prefix);
    }
    clean(&format!(
        "{}/{}",
        prefix.trim_end_matches('/'),
        path.trim_start_matches('/')
    ))
}

pub fn normalize_route(path: &str) -> String {
    normalize_route_inner(path, false)
}

pub fn normalize_route_for_matching(path: &str) -> String {
    normalize_route_inner(path, true)
}

fn normalize_route_inner(path: &str, preserve_params: bool) -> String {
    let clean = if preserve_params {
        clean_path_for_matching(path)
    } else {
        clean_path(path)
    };
    let mut out = Vec::new();
    let mut in_braced_wildcard = false;
    for segment in clean.trim_start_matches('/').split('/') {
        if segment.is_empty() {
            continue;
        }
        if in_braced_wildcard {
            if segment.ends_with('}') {
                in_braced_wildcard = false;
            }
            continue;
        }
        if segment.starts_with('{') && !segment.contains('}') {
            in_braced_wildcard = true;
            out.push("**".to_string());
        } else if segment.contains('*') && segment.starts_with('{') && segment.ends_with('}') {
            out.push("**".to_string());
        } else if segment.starts_with(':') {
            out.push(if preserve_params {
                segment.to_string()
            } else {
                "*".to_string()
            });
        } else if segment == "*" {
            out.push("*".to_string());
        } else {
            out.push(segment.to_string());
        }
    }
    if out.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", out.join("/"))
    }
}

fn clean_path(path: &str) -> String {
    let path = path.split(['?', '#']).next().unwrap_or(path).trim();
    normalize_slashes(path)
}

fn clean_path_for_matching(path: &str) -> String {
    let path = path.split('#').next().unwrap_or(path).trim();
    let path = path
        .match_indices('?')
        .find_map(|(index, _)| {
            let segment = path[..index].rsplit('/').next().unwrap_or_default();
            let at_segment_end = matches!(path.as_bytes().get(index + 1), None | Some(b'/'));
            (!(at_segment_end && segment.starts_with(':'))).then_some(&path[..index])
        })
        .unwrap_or(path)
        .trim_end();
    normalize_slashes(path)
}

fn normalize_slashes(path: &str) -> String {
    let path = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    if path.len() > 1 {
        path.trim_end_matches('/').to_string()
    } else {
        path
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
