pub fn exports_to_entry_path(exports: &serde_json::Value) -> Option<String> {
    exports_to_entry_path_for_load(exports, WorkspaceLoadKind::Import)
}

pub fn exports_to_entry_path_for_load(
    exports: &serde_json::Value,
    load: WorkspaceLoadKind,
) -> Option<String> {
    entry_for_load(exports.get(".").unwrap_or(exports), load, false, None)
}

include!("target.rs");

include!("reverse_pattern.rs");

fn entry_for_load(
    value: &serde_json::Value,
    load: WorkspaceLoadKind,
    internal: bool,
    capture: Option<&str>,
) -> Option<String> {
    conditional_entry(value, load, internal, capture, &[])
}

fn conditional_entry(
    value: &serde_json::Value,
    load: WorkspaceLoadKind,
    internal: bool,
    capture: Option<&str>,
    conditions: &[String],
) -> Option<String> {
    match conditional_target(value, load, internal, conditions) {
        PackageTarget::Selected(path) => mapped_path(path, capture),
        // Preserve the workspace compatibility fallback only after a miss.
        PackageTarget::Unmatched => {
            let fallback = fallback_export_entry(value, load)?;
            if capture.is_none() {
                Some(fallback)
            } else {
                mapped_path(&fallback, capture)
            }
        }
        PackageTarget::Blocked | PackageTarget::Invalid => None,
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
    conditional_subpath(exports, subpath, load, &[])
}

fn conditional_subpath(exports: &serde_json::Value, subpath: &str, load: WorkspaceLoadKind, conditions: &[String]) -> Option<String> {
    let (value, capture) = matching_subpath(exports, subpath)?;
    conditional_entry(value, load, subpath.starts_with('#'), capture, conditions)
}

fn mapped_path(target: &str, capture: Option<&str>) -> Option<String> {
    let Some(segment) = capture else {
        return target_path(target);
    };
    // Validate the capture independently, even when the target adds a prefix.
    // Query and fragment wildcards never contribute to the local filename.
    let path = if target.starts_with("./") {
        target.split(['?', '#']).next()?
    } else {
        target
    };
    if !supported_pattern(path) || !valid_segments(segment) {
        return None;
    }
    target_path(&target.replacen('*', segment, 1))
}

fn supported_pattern(target: &str) -> bool {
    target.matches('*').nth(1).is_none()
}

// Recognition is independent of whether the matched key resolves. A blocked
// imports key is a known unresolved dependency, never an external package.
fn matching_subpath<'a, 'b>(
    exports: &'a serde_json::Value,
    subpath: &'b str,
) -> Option<(&'a serde_json::Value, Option<&'b str>)> {
    let serde_json::Value::Object(map) = exports else {
        return None;
    };

    if let Some(value) = map.get(subpath) {
        return Some((value, None));
    }

    let key = if subpath.starts_with('#') {
        crate::ts_resolver::strip_specifier_query_fragment(subpath)
    } else {
        subpath
    };
    let fallback = (key.len() != subpath.len()).then_some(key);
    if let Some(value) = fallback.and_then(|key| map.get(key)) {
        return Some((value, None));
    }

    let mut patterns: Vec<_> = map
        .iter()
        .filter_map(|(pattern, value)| Some((pattern, value, pattern.find('*')?)))
        .collect();
    patterns.sort_by(compare_export_patterns);

    // A suffix can be literal pattern text (#foo/*?raw), but a generic
    // wildcard (#foo/*) must not substitute loader metadata into a filename.
    for candidate in std::iter::once(subpath).chain(fallback) {
        for &(pattern, value, star_idx) in &patterns {
            let suffix = &pattern[star_idx + 1..];
            let Some(capture) = candidate
                .strip_prefix(&pattern[..star_idx])
                .and_then(|rest| rest.strip_suffix(suffix))
            else {
                continue;
            };
            if suffix.contains('*')
                || capture.is_empty()
                || (fallback.is_some() && capture.contains(['?', '#']))
            {
                continue;
            }
            return Some((value, Some(capture)));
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

include!("exports_strict.rs");
