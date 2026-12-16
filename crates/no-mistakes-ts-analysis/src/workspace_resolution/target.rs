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
    use PackageTarget::{Blocked, Invalid, Selected, Unmatched};
    match value {
        serde_json::Value::String(path) if valid_target(path, internal) => Selected(path),
        serde_json::Value::Null => Blocked,
        serde_json::Value::Array(items) if items.is_empty() => Blocked,
        serde_json::Value::Array(items) => {
            let mut last = Unmatched;
            for item in items {
                match package_target(item, load, internal) {
                    Unmatched => {}
                    result @ Selected(_) => return result,
                    result => last = result,
                }
            }
            last
        }
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                let applies = matches!(
                    key.as_str(),
                    "node" | "node-addons" | "module-sync" | "default"
                ) || match load {
                    WorkspaceLoadKind::Import => key == "import",
                    WorkspaceLoadKind::Require => key == "require",
                    WorkspaceLoadKind::Type => key == "types" || key == "import",
                };
                if applies {
                    let result = package_target(item, load, internal);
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
