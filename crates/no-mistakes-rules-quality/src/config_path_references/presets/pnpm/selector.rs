use regex::Regex;
use std::sync::LazyLock;

/// `name{dir}[ref]`, where `name` and `[ref]` are optional.
static BRACED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[^.{}\[\]][^{}\[\]]*)?\{([^}]+)\}(?:\[[^\]]+\])?$")
        .expect("pnpm selector pattern is valid")
});

/// The folder that a pnpm selector names, parsed in pnpm's own order: the
/// `...` and `^` markers, then a location, then `{dir}`. A selector that
/// starts with `./` is a path as a whole, so `[ref]` stays part of it.
pub(super) fn path(selector: &str) -> Option<&str> {
    if selector.starts_with('!') {
        return None;
    }
    let selector = selector
        .strip_suffix("...")
        .map_or(selector, |rest| rest.strip_suffix('^').unwrap_or(rest));
    let selector = selector
        .strip_prefix("...")
        .map_or(selector, |rest| rest.strip_prefix('^').unwrap_or(rest));
    let path = if selector.starts_with("./") {
        selector
    } else {
        BRACED.captures(selector)?.get(1)?.as_str()
    };
    let is_root = matches!(path, "." | "./");
    let is_outside = path.starts_with('/') || path.split('/').next() == Some("..");
    (!is_root && !is_outside).then_some(path)
}

/// Whether a selector with a part that is not known yet names a folder. A name
/// such as `$PACKAGE` does not.
pub(super) fn names_folder(selector: &str) -> bool {
    let selector = selector.strip_prefix("...").unwrap_or(selector);
    let selector = selector.strip_prefix('^').unwrap_or(selector);
    selector.starts_with("./") || selector.starts_with('{')
}
