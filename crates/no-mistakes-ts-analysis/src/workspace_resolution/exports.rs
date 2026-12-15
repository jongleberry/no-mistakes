pub fn exports_to_entry_path(exports: &serde_json::Value) -> Option<String> {
    exports_to_entry_path_for_load(exports, WorkspaceLoadKind::Import)
}

pub fn exports_to_entry_path_for_load(
    exports: &serde_json::Value,
    load: WorkspaceLoadKind,
) -> Option<String> {
    runtime_export_entry(exports, load).or_else(|| fallback_export_entry(exports, load))
}

fn runtime_export_entry(exports: &serde_json::Value, load: WorkspaceLoadKind) -> Option<String> {
    match exports {
        serde_json::Value::String(s) => Some(s.clone()),
        // Arrays are ordered alternatives. A condition with no match or an
        // invalid package target must not displace a later valid reader.
        serde_json::Value::Array(entries) => entries.iter().find_map(|entry| {
            runtime_export_entry(entry, load).filter(|path| {
                path.strip_prefix("./").is_some_and(|relative| {
                    !relative.split('/').any(|part| {
                        matches!(part, "." | "..") || part.eq_ignore_ascii_case("node_modules")
                    })
                })
            })
        }),
        serde_json::Value::Object(map) => {
            if let Some(dot) = map.get(".") {
                return runtime_export_entry(dot, load);
            }
            for (key, value) in map {
                let applies = key == "default"
                    || match load {
                        WorkspaceLoadKind::Import => key == "import",
                        WorkspaceLoadKind::Require => matches!(key.as_str(), "require" | "node"),
                        WorkspaceLoadKind::Type => key == "types" || key == "import",
                    };
                if applies {
                    if let Some(resolved) = runtime_export_entry(value, load) {
                        return Some(resolved);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

fn fallback_export_entry(exports: &serde_json::Value, load: WorkspaceLoadKind) -> Option<String> {
    match exports {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Object(map) => {
            if let Some(dot) = map.get(".") {
                return fallback_export_entry(dot, load);
            }
            condition_order(load).iter().find_map(|key| {
                map.get(*key)
                    .and_then(|value| fallback_export_entry(value, load))
            })
        }
        _ => None,
    }
}

fn condition_order(load: WorkspaceLoadKind) -> [&'static str; 4] {
    match load {
        WorkspaceLoadKind::Import => ["import", "default", "require", "types"],
        WorkspaceLoadKind::Require => ["require", "default", "import", "types"],
        WorkspaceLoadKind::Type => ["types", "import", "default", "require"],
    }
}

#[inline(never)]
pub fn resolve_export_subpath(exports: &serde_json::Value, subpath: &str) -> Option<String> {
    resolve_export_subpath_for_load(exports, subpath, WorkspaceLoadKind::Import)
}

#[inline(never)]
pub fn resolve_export_subpath_for_load(
    exports: &serde_json::Value,
    subpath: &str,
    load: WorkspaceLoadKind,
) -> Option<String> {
    let serde_json::Value::Object(map) = exports else {
        return None;
    };

    if let Some(value) = map.get(subpath) {
        return exports_to_entry_path_for_load(value, load);
    }

    let mut patterns = Vec::new();
    for (pattern, value) in map {
        if let Some(star_idx) = pattern.find('*') {
            patterns.push((pattern, value, star_idx));
        }
    }
    patterns.sort_by(compare_export_patterns);

    for (pattern, value, star_idx) in patterns {
        if pattern[star_idx + 1..].contains('*') {
            continue;
        }
        let prefix = &pattern[..star_idx];
        let suffix = &pattern[star_idx + 1..];
        let Some(capture) = subpath
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(suffix))
        else {
            continue;
        };
        if capture.is_empty() {
            continue;
        }
        let Some(target) = exports_to_entry_path_for_load(value, load) else {
            continue;
        };
        match target.matches('*').count() {
            0 => return Some(target),
            1 => return Some(target.replacen('*', capture, 1)),
            _ => {}
        }
    }

    None
}

fn compare_export_patterns(
    (a, _, a_star): &(&String, &serde_json::Value, usize),
    (b, _, b_star): &(&String, &serde_json::Value, usize),
) -> Ordering {
    let star_order = b_star.cmp(a_star);
    if star_order != Ordering::Equal {
        return star_order;
    }
    let length_order = b.len().cmp(&a.len());
    if length_order != Ordering::Equal {
        return length_order;
    }
    a.cmp(b)
}

#[inline(never)]
pub fn package_name_and_subpath(specifier: &str) -> Option<(String, Option<String>)> {
    if specifier.starts_with('.') || specifier.starts_with('/') {
        return None;
    }

    let mut parts = specifier.splitn(3, '/');
    let first = parts.next().unwrap_or("");
    if first.starts_with('@') {
        let scope_pkg = parts.next()?;
        let name_len = first.len() + 1 + scope_pkg.len();
        let subpath = specifier
            .get(name_len + 1..)
            .map(|rest| format!("./{rest}"));
        return Some((specifier[..name_len].to_string(), subpath));
    }

    let subpath = specifier
        .get(first.len() + 1..)
        .map(|rest| format!("./{rest}"));
    Some((first.to_string(), subpath))
}

include!("load_kind.rs");
