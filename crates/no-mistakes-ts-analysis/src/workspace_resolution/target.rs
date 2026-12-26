// Node PACKAGE_TARGET_RESOLVE (internal/modules/esm/resolve.js). An unmatched
// condition is undefined. A blocked target is null and stops its condition
// object, but an enclosing array may still select another alternative.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PackageTarget<'a> {
    Unmatched,
    Blocked,
    Invalid,
    Selected(&'a str),
}

fn package_target(
    value: &serde_json::Value,
    load: WorkspaceLoadKind,
    internal: bool,
) -> PackageTarget<'_> {
    conditional_target(value, load, internal, &[])
}

fn conditional_target<'a>(
    value: &'a serde_json::Value,
    load: WorkspaceLoadKind,
    internal: bool,
    conditions: &[String],
) -> PackageTarget<'a> {
    use PackageTarget::{Blocked, Invalid, Selected, Unmatched};
    match value {
        serde_json::Value::String(path) if valid_target(path, internal) => Selected(path),
        serde_json::Value::Null => Blocked,
        serde_json::Value::Array(items) if items.is_empty() => Blocked,
        serde_json::Value::Array(items) => {
            let mut last = Unmatched;
            for item in items {
                match conditional_target(item, load, internal, conditions) {
                    Unmatched => {}
                    result @ Selected(_) => return result,
                    result => last = result,
                }
            }
            last
        }
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                let applies = conditions.contains(key) || matches!(
                    key.as_str(),
                    "node" | "node-addons" | "module-sync" | "default"
                ) || match load {
                    WorkspaceLoadKind::Import => key == "import",
                    WorkspaceLoadKind::Require => key == "require",
                    WorkspaceLoadKind::Type => key == "types" || key == "import",
                };
                if applies {
                    let result = conditional_target(item, load, internal, conditions);
                    if result != Unmatched {
                        return result;
                    }
                }
            }
            Unmatched
        }
        _ => Invalid,
    }
}

fn valid_target(path: &str, internal: bool) -> bool {
    let Some(relative) = path.strip_prefix("./") else {
        // Only imports can redirect to another package. Resolution failure
        // of that package does not authorize trying the next local file.
        return internal
            && !path.starts_with('/')
            && !path.starts_with("../")
            && url::Url::parse(path).is_err();
    };
    valid_segments(relative)
}

fn valid_segments(relative: &str) -> bool {
    relative.split(['/', '\\']).all(|segment| {
        let decoded = percent_encoding::percent_decode_str(segment).decode_utf8_lossy();
        !matches!(decoded.as_ref(), "." | "..") && !decoded.eq_ignore_ascii_case("node_modules")
    })
}

// Selection precedes URL-to-file conversion. An encoded separator fails
// conversion and must not cause an array to try another alternative.
fn target_path(path: &str) -> Option<String> {
    if !path.starts_with("./") {
        return Some(path.to_owned());
    }
    // A file URL treats raw backslashes as path separators. Decode
    // only after splitting, so encoded separators remain detectable.
    let relative = path.split(['?', '#']).next()?;
    let mut parts = Vec::new();
    for segment in relative.split(['/', '\\']) {
        let decoded = percent_encoding::percent_decode_str(segment)
            .decode_utf8()
            .ok()?;
        if decoded.contains(['/', '\\']) {
            return None;
        }
        parts.push(decoded);
    }
    Some(parts.join("/"))
}

// Only a syntactically valid package redirect can leave the workspace.
// A matched but malformed imports key must still fail resolve-check.
fn external_package_name(target: &str) -> Option<String> {
    let (name, subpath) = package_name_and_subpath(target)?;
    // Node checks the complete package name, including the scope. Keep
    // encoded separators and malformed subpaths out of external redirects.
    let valid_name = !name.contains(['%', '\\', '?', '#'])
        && !name.contains(char::is_control)
        && name.split('/').all(|part| !matches!(part, "" | "." | ".."));
    (valid_name && subpath.as_deref().is_none_or(valid_external_subpath)).then_some(name)
}

fn valid_external_subpath(subpath: &str) -> bool {
    let path = subpath.strip_prefix("./").unwrap_or(subpath);
    !subpath.contains(['?', '#', ':', '*'])
        && !subpath.contains(char::is_whitespace)
        && valid_segments(path)
        && path.split('/').all(|part| {
            !part.is_empty()
                && percent_encoding::percent_decode_str(part)
                    .decode_utf8()
                    .is_ok_and(|s| !s.contains(['/', '\\', '\0']))
        })
}

impl IndexedWorkspaceMap {
    pub fn imports_external_package(
        &self,
        specifier: &str,
        importer: &Path,
        load: WorkspaceLoadKind,
    ) -> bool {
        self.imports_external_package_with_conditions(specifier, importer, load, &[])
    }

    pub fn imports_external_package_with_conditions(
        &self,
        specifier: &str,
        importer: &Path,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> bool {
        specifier.starts_with('#')
            && specifier != "#"
            && !specifier.ends_with('/')
            && self
                .nearest_package(importer)
                .and_then(|package| matching_subpath(package.imports.as_ref()?, specifier))
                .and_then(|(value, capture)| {
                    match conditional_target(value, load, true, conditions) {
                        PackageTarget::Selected(raw) => mapped_path(raw, capture),
                        _ => None,
                    }
                })
                // CommonJS converts imports redirects to file paths. A builtin
                // produces a node: URL, which only the ESM loader accepts here.
                .filter(|target| load != WorkspaceLoadKind::Require || !is_builtin_redirect(target))
                .and_then(|target| external_package_name(&target))
                .is_some_and(|name| {
                    self.package_by_name(&name).is_none()
                        && self.self_referencing_package(&name, Some(importer)).is_none()
                })
    }
}

// The general dependency check recognizes an entire package by its root.
// The loader matches the complete request against Node's builtinModules.
fn is_builtin_redirect(target: &str) -> bool {
    if !target.contains('/') {
        return crate::ts_resolver::is_bare_node_builtin(target);
    }
    matches!(
        target,
        "assert/strict"
            | "dns/promises"
            | "fs/promises"
            | "inspector/promises"
            | "path/posix"
            | "path/win32"
            | "readline/promises"
            | "stream/consumers"
            | "stream/promises"
            | "stream/web"
            | "timers/promises"
            | "util/types"
    )
}
